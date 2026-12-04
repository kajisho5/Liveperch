//! The record screen and the CSV (issue #15), from a made-up record of one stream.

use liveperch_core::export::{self, Lang};
use liveperch_core::history::{self, Trend, What};
use liveperch_core::record::{Event, Header, Line, NoticeKind, Record, Sample, WallTime, FORMAT};
use liveperch_core::screen::Tone;
use liveperch_core::state::{Line as Look, Mark};

/// 2026-12-04 09:00:00 in Japan.
const START: u64 = 1_796_342_400_000;

fn at(s: u64) -> WallTime {
    WallTime(START + s * 1000)
}

fn sample(s: u64, status: &str, cache: u64) -> Line {
    Line::Sample(Sample { t: at(s), status: status.into(), bitrate: 6_000_000, duration: Some(s), cache: Some(cache) })
}

/// Streaming from 0 s. The cache rises from 40 s, the unit reports Interrupted at 60 s and
/// Flushing at 70 s, then Streaming at 80 s. Not read from 90 s to 100 s.
fn made_up() -> Record {
    let mut lines = Vec::new();
    for s in 0..=120u64 {
        if (91..100).contains(&s) {
            continue;
        }
        let (status, cache) = match s {
            0..40 => ("Streaming", 2),
            40..60 => ("Streaming", 2 + (s - 40)),
            60..70 => ("Interrupted", 22 + (s - 60) * 2),
            70..80 => ("Flushing", 42 - (s - 70) * 4),
            _ => ("Streaming", 0),
        };
        if s == 60 {
            lines.push(Line::Event(Event::StatusChanged { t: at(s), from: "Streaming".into(), to: "Interrupted".into() }));
        }
        if s == 70 {
            lines.push(Line::Event(Event::StatusChanged { t: at(s), from: "Interrupted".into(), to: "Flushing".into() }));
        }
        if s == 80 {
            lines.push(Line::Event(Event::StatusChanged { t: at(s), from: "Flushing".into(), to: "Streaming".into() }));
        }
        if s == 100 {
            lines.push(Line::Event(Event::ReadAgain { t: at(s) }));
        }
        lines.push(sample(s, status, cache));
        if s == 52 {
            lines.push(Line::Event(Event::NoticeRaised { t: at(s), kind: NoticeKind::CacheRose }));
        }
        if s == 60 {
            lines.push(Line::Event(Event::NoticeRaised { t: at(s), kind: NoticeKind::Interrupted }));
        }
        if s == 62 {
            lines.push(Line::Event(Event::Acknowledged { t: at(s), kind: NoticeKind::CacheRose }));
            lines.push(Line::Event(Event::Acknowledged { t: at(s), kind: NoticeKind::Interrupted }));
        }
        if s == 70 {
            lines.push(Line::Event(Event::NoticeOver { t: at(s), kind: NoticeKind::Interrupted }));
        }
        if s == 90 {
            lines.push(Line::Event(Event::NotRead { t: WallTime(at(s).0 + 3000) }));
        }
    }
    Record {
        header: Header {
            format: FORMAT,
            started_at: at(0),
            unit_name: "Main".into(),
            unit_address: "192.0.2.21".into(),
            product_name: Some("Web Presenter HD".into()),
            software_version: None,
        },
        lines,
        cut_short: false,
    }
}

#[test]
fn the_csv_has_no_row_for_the_time_not_read() {
    let csv = export::csv(&made_up(), Lang::En, 540);
    assert!(csv.starts_with('\u{feff}'));
    let rows: Vec<&str> = csv.trim_start_matches('\u{feff}').split("\r\n").filter(|r| !r.is_empty()).collect();
    // Names with a comma are quoted (RFC 4180).
    assert!(rows[0].starts_with("\"Time (this PC's clock, UTC+09:00)\",Time (UTC),Status (the unit's word),\"Bitrate (bps"));
    // No reading between 09:01:31 and 09:01:39: the gap stays empty.
    for s in 91..100 {
        let local = format!("2026-12-04 09:01:{:02}.", s - 60);
        assert!(!rows.iter().any(|r| r.starts_with(&local) && r.contains(",6000000,")), "a reading at {local}");
    }
    assert!(rows.iter().any(|r| r == &"2026-12-04 09:01:30.000,2026-12-04 00:01:30.000,Streaming,6000000,0,90,"));
    assert!(rows.iter().any(|r| r.ends_with(",,,,,Not read from here")));
    assert!(rows.iter().any(|r| r.ends_with(",,,,,Status changed: Streaming → Interrupted")));
    // A reading and the number as the unit gave it: bps, not rounded.
    assert!(rows.iter().any(|r| r == &"2026-12-04 09:00:45.000,2026-12-04 00:00:45.000,Streaming,6000000,7,45,"));
}

#[test]
fn the_csv_in_japanese() {
    let csv = export::csv(&made_up(), Lang::Ja, 540);
    assert!(csv.contains("時刻（この PC の時計、UTC+09:00）,時刻（UTC）,状態（本体の言葉）"));
    assert!(csv.contains("知らせが出た（いますぐ）：本体が Interrupted を返した"));
    // The unit's words are not translated.
    assert!(csv.contains(",Interrupted,"));
}

#[test]
fn the_record_screen_cuts_the_line_where_it_was_not_read() {
    let h = history::history(&made_up());
    assert_eq!(h.from, at(0));
    assert_eq!(h.to, at(120));
    assert_eq!(h.runs.len(), 2);
    assert_eq!(h.runs[0].last().unwrap().t, at(90));
    assert_eq!(h.runs[1].first().unwrap().t, at(100));
}

#[test]
fn each_second_takes_the_look_of_its_status_and_notices() {
    let h = history::history(&made_up());
    let point = |s: u64| *h.runs.iter().flatten().find(|p| p.t == at(s)).unwrap();
    assert_eq!((point(10).line, point(10).tone), (Look::WhiteSolid, Tone::Plain));
    // The cache rose at 52 s: amber, while still Streaming.
    assert_eq!((point(55).line, point(55).tone), (Look::AmberDashed, Tone::Amber));
    assert_eq!((point(65).line, point(65).tone), (Look::RedDashed, Tone::Red));
    // Flushing, with "the cache rose" still on: amber.
    assert_eq!(point(75).tone, Tone::Amber);
}

#[test]
fn what_happened_newest_first_one_row_for_interrupted() {
    let h = history::history(&made_up());
    let rows: Vec<_> = h.happened.iter().map(|r| (r.t, r.mark, r.what.clone())).collect();
    let oldest_first: Vec<_> = rows.iter().rev().collect();
    // The status at the start.
    assert_eq!(oldest_first[0].0, at(0));
    assert_eq!(oldest_first[0].1, Some(Mark::Normal));
    assert_eq!(oldest_first[0].2, What::Started { word: "Streaming".into() });
    // The cache rose: from its lowest in the 30 s before, to the cache then.
    assert_eq!(oldest_first[1], &(at(52), Some(Mark::LookAtThis), What::CacheRose { from: 2, to: 14, over_ms: 12_000 }));
    // Interrupted is one row, and the cache was rising after it.
    let interrupted: Vec<_> = rows.iter().filter(|r| r.0 == at(60)).collect();
    assert_eq!(interrupted.len(), 1);
    assert_eq!(interrupted[0].1, Some(Mark::Stopped));
    assert!(matches!(&interrupted[0].2, What::Status { word, cache: Some(22), then: Some(Trend::Rising) } if word == "Interrupted"));
    // One row for one press of "I have seen this".
    assert_eq!(rows.iter().filter(|r| r.2 == What::Acknowledged).count(), 1);
    // Flushing, and the cache going down.
    assert!(rows.iter().any(|r| matches!(&r.2, What::Status { word, then: Some(Trend::GoingDown), .. } if word == "Flushing")));
    // Not read, and read again.
    assert!(rows.iter().any(|r| r.2 == What::NotRead && r.1 == Some(Mark::NotYet)));
    assert!(rows.iter().any(|r| matches!(&r.2, What::ReadAgain { word: Some(w) } if w == "Streaming")));
    // The end of a notice is not a row.
    assert_eq!(rows.len(), 8);
    // The marks on the state line are the rows with a mark.
    assert_eq!(h.marks.len(), 7);
}

#[test]
fn the_latest_record_of_a_unit() {
    use liveperch_core::record::{latest_of, Writer};
    let folder = std::env::temp_dir().join(format!("liveperch-latest-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let header = |started: u64, address: &str| Header {
        format: FORMAT,
        started_at: at(started),
        unit_name: "Main".into(),
        unit_address: address.into(),
        product_name: None,
        software_version: None,
    };
    assert_eq!(latest_of(&folder, "192.0.2.21").unwrap(), None);
    Writer::create(&folder, &header(0, "192.0.2.21")).unwrap();
    let newer = Writer::create(&folder, &header(600, "192.0.2.21")).unwrap().path().to_owned();
    Writer::create(&folder, &header(900, "192.0.2.22")).unwrap();
    std::fs::write(folder.join("liveperch-broken.jsonl"), "not a record\n").unwrap();
    assert_eq!(latest_of(&folder, "192.0.2.21").unwrap(), Some(newer));
    std::fs::remove_dir_all(&folder).unwrap();
}
