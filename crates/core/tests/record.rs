//! The record (issue #9): appended lines, gaps kept as gaps, files cut short, unknown formats,
//! and removing old files.

use liveperch_core::alert::Kind;
use liveperch_core::reading::{Livestream, UnitStatus};
use liveperch_core::record::{self, Event, Header, Line, NoticeKind, Piece, RecordError, Sample, WallTime, Writer};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

fn temp_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("liveperch-record-{}-{test}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 2026-12-04 07:30:15 UTC.
const T0: u64 = 1_796_369_415_000;

fn at(seconds: u64) -> WallTime {
    WallTime(T0 + seconds * 1000)
}

fn header() -> Header {
    Header {
        format: record::FORMAT,
        started_at: at(0),
        unit_name: "Main".into(),
        unit_address: "192.0.2.21".into(),
        product_name: Some("Blackmagic Streaming Encoder HD".into()),
        software_version: Some("3.4".into()),
    }
}

fn sample(seconds: u64, cache: Option<u64>) -> Sample {
    let reading = Livestream { status: UnitStatus::Streaming, bitrate: 4_123_457, duration: Some(seconds), cache };
    Sample::new(at(seconds), &reading)
}

#[test]
fn written_lines_read_back_exactly() {
    let dir = temp_dir("roundtrip");
    let mut writer = Writer::create(&dir, &header()).unwrap();
    assert_eq!(writer.path().file_name().unwrap(), "liveperch-20261204T073015Z-192.0.2.21.jsonl");
    let lines = vec![
        Line::Event(Event::StatusChanged { t: at(0), from: "Idle".into(), to: "Streaming".into() }),
        Line::Sample(sample(0, Some(0))),
        Line::Sample(sample(1, None)),
        Line::Event(Event::NoticeRaised { t: at(1), kind: Kind::CacheRose.into() }),
        Line::Event(Event::Acknowledged { t: at(2), kind: NoticeKind::CacheRose }),
        Line::Event(Event::NotRead { t: at(4) }),
        Line::Event(Event::ReadAgain { t: at(9) }),
        Line::Sample(sample(9, Some(12))),
        Line::Event(Event::NoticeOver { t: at(40), kind: NoticeKind::CacheRose }),
    ];
    for line in &lines {
        match line {
            Line::Sample(s) => writer.sample(s).unwrap(),
            Line::Event(e) => writer.event(e).unwrap(),
        }
    }
    let read = record::read(writer.path()).unwrap();
    assert_eq!(read.header, header());
    assert_eq!(read.lines, lines);
    assert!(!read.cut_short);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_format_is_on_the_first_line_and_absent_numbers_stay_absent() {
    let dir = temp_dir("shape");
    let mut writer = Writer::create(&dir, &header()).unwrap();
    writer.sample(&sample(1, None)).unwrap();
    let text = std::fs::read_to_string(writer.path()).unwrap();
    let rows: Vec<&str> = text.lines().collect();
    assert!(rows[0].contains(r#""liveperch_record":1"#), "{}", rows[0]);
    assert!(!rows[1].contains("cache"), "an absent cache is not written as 0 or null: {}", rows[1]);
    assert!(rows[1].contains(r#""bitrate":4123457"#), "the number is kept as it was: {}", rows[1]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_existing_file_is_never_written_over() {
    let dir = temp_dir("no-overwrite");
    let _first = Writer::create(&dir, &header()).unwrap();
    let second = Writer::create(&dir, &header());
    assert_eq!(second.unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_file_name_uses_the_utc_date_on_a_leap_day() {
    let dir = temp_dir("leap-day");
    // 2028-02-29 23:59:59 UTC.
    let writer = Writer::create(&dir, &Header { started_at: WallTime(1_835_481_599_000), ..header() }).unwrap();
    assert_eq!(writer.path().file_name().unwrap(), "liveperch-20280229T235959Z-192.0.2.21.jsonl");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_ipv6_address_makes_a_safe_file_name() {
    let dir = temp_dir("ipv6");
    let writer = Writer::create(&dir, &Header { unit_address: "fd00::22".into(), ..header() }).unwrap();
    assert_eq!(writer.path().file_name().unwrap(), "liveperch-20261204T073015Z-fd00--22.jsonl");
    assert_eq!(writer.path().parent().unwrap(), dir);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn text_of(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

const HEADER: &str = r#"{"liveperch_record":1,"started_at":1796369415000,"unit_name":"Main","unit_address":"192.0.2.21"}"#;

#[test]
fn a_file_cut_while_writing_keeps_every_line_before_the_cut() {
    let whole = text_of(&[
        HEADER,
        r#"{"t":1796369415000,"status":"Streaming","bitrate":4000000,"cache":1}"#,
        r#"{"t":1796369416000,"status":"Streaming","bitrate":4000000,"cache":2}"#,
    ]);
    let cut = format!("{whole}{}", r#"{"t":1796369417000,"status":"Strea"#);
    let read = record::from_text(&cut).unwrap();
    assert!(read.cut_short);
    assert_eq!(read.lines.len(), 2);
    // A whole file is not "cut short".
    assert!(!record::from_text(&whole).unwrap().cut_short);
}

#[test]
fn a_broken_line_in_the_middle_is_refused_with_its_number() {
    let text = text_of(&[
        HEADER,
        r#"{"t":1796369415000,"status":"Streaming","bitrate":4000000}"#,
        r#"{"t":1796369416000,"status":"#,
        r#"{"t":1796369417000,"status":"Streaming","bitrate":4000000}"#,
    ]);
    assert!(matches!(record::from_text(&text), Err(RecordError::BrokenLine { line: 3, .. })));
    let unknown_event = text_of(&[HEADER, r#"{"t":1796369415000,"event":"something_else"}"#]);
    assert!(matches!(record::from_text(&unknown_event), Err(RecordError::BrokenLine { line: 2, .. })));
}

#[test]
fn another_format_is_refused_with_the_reason() {
    let text = text_of(&[r#"{"liveperch_record":2,"started_at":0,"something":"new"}"#]);
    assert!(matches!(record::from_text(&text), Err(RecordError::UnknownFormat(2))));
    assert!(matches!(record::from_text(""), Err(RecordError::Empty)));
    assert!(matches!(record::from_text("unit,status\n"), Err(RecordError::NoHeader(_))));
    assert!(matches!(record::from_text(&text_of(&[r#"{"status":"Idle"}"#])), Err(RecordError::NoHeader(_))));
}

fn record_of(lines: Vec<Line>) -> record::Record {
    record::Record { header: header(), lines, cut_short: false }
}

#[test]
fn a_time_not_read_comes_back_as_a_gap() {
    let rec = record_of(vec![
        Line::Sample(sample(0, Some(1))),
        Line::Sample(sample(1, Some(2))),
        Line::Event(Event::NotRead { t: at(4) }),
        Line::Event(Event::ReadAgain { t: at(9) }),
        Line::Sample(sample(9, Some(30))),
        Line::Sample(sample(10, Some(31))),
    ]);
    let pieces = record::range(&rec, at(0), at(10));
    assert_eq!(pieces.len(), 3);
    assert!(matches!(&pieces[0], Piece::Read(s) if s.len() == 2));
    assert_eq!(pieces[1], Piece::NotRead { from: at(1), to: at(9) });
    assert!(matches!(&pieces[2], Piece::Read(s) if s.len() == 2 && s[0].cache == Some(30)));
}

#[test]
fn missing_lines_are_a_gap_even_without_an_event() {
    // Liveperch was closed between the two: 3 seconds or more without a line is a gap.
    let rec = record_of(vec![Line::Sample(sample(0, Some(1))), Line::Sample(sample(3, Some(1)))]);
    assert_eq!(record::range(&rec, at(0), at(3))[1], Piece::NotRead { from: at(0), to: at(3) });
    let rec = record_of(vec![Line::Sample(sample(0, Some(1))), Line::Sample(sample(2, Some(1)))]);
    assert_eq!(record::range(&rec, at(0), at(3)).len(), 1);
}

#[test]
fn a_range_returns_only_its_readings() {
    let rec = record_of((0..10).map(|s| Line::Sample(sample(s, Some(s)))).collect());
    let pieces = record::range(&rec, at(3), at(5));
    let Piece::Read(samples) = &pieces[0] else { panic!() };
    assert_eq!(samples.iter().map(|s| s.cache.unwrap()).collect::<Vec<_>>(), vec![3, 4, 5]);
    assert!(record::range(&rec, at(20), at(30)).is_empty());
}

#[test]
fn stream_boundaries() {
    use UnitStatus::*;
    assert!(record::starts_a_stream(None, &Streaming));
    assert!(record::starts_a_stream(Some(&Idle), &Connecting));
    assert!(record::starts_a_stream(Some(&Idle), &Unknown("Busy".into())));
    assert!(!record::starts_a_stream(None, &Idle));
    assert!(!record::starts_a_stream(Some(&Streaming), &Interrupted));
    assert!(record::ends_a_stream(&Idle));
    assert!(!record::ends_a_stream(&Flushing));
}

#[test]
fn old_record_files_are_removed_and_nothing_else() {
    let dir = temp_dir("remove-old");
    let old = Writer::create(&dir, &header()).unwrap().path().to_owned();
    let new = Writer::create(&dir, &Header { started_at: at(60), ..header() }).unwrap().path().to_owned();
    let other = dir.join("notes.jsonl");
    std::fs::write(&other, "not a record").unwrap();

    let now = SystemTime::now();
    let days = |d: u64| Duration::from_secs(d * 24 * 60 * 60);
    for path in [&old, &other] {
        std::fs::File::options().write(true).open(path).unwrap().set_modified(now - days(31)).unwrap();
    }
    std::fs::File::options().write(true).open(&new).unwrap().set_modified(now - days(29)).unwrap();

    let removed = record::remove_old(&dir, record::KEEP_DEFAULT, now).unwrap();
    assert_eq!(removed, vec![old.clone()]);
    assert!(!old.exists() && new.exists() && other.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn keep_default_is_thirty_days() {
    assert_eq!(record::KEEP_DEFAULT, Duration::from_secs(30 * 24 * 60 * 60));
}
