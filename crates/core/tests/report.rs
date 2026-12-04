//! The report (issue #16), from made-up records.

use liveperch_core::export::{self, Lang};
use liveperch_core::record::{Event, Header, Line, NoticeKind, Record, Sample, WallTime, FORMAT};

/// 2026-12-04 09:00:00 in Japan.
const START: u64 = 1_796_342_400_000;
/// When the report says it was made: 10:02 in Japan.
const MADE: WallTime = WallTime(START + 62 * 60_000);

fn at(s: u64) -> WallTime {
    WallTime(START + s * 1000)
}

fn header(name: &str) -> Header {
    Header {
        format: FORMAT,
        started_at: at(0),
        unit_name: name.into(),
        unit_address: "192.0.2.21".into(),
        product_name: Some("Web Presenter HD".into()),
        software_version: Some("3.4".into()),
    }
}

/// 30 minutes of Streaming. The unit reports Interrupted from 25:00 to 25:30.
fn half_an_hour() -> Record {
    let mut lines = Vec::new();
    for s in 0..=1800u64 {
        let status = if (1500..1530).contains(&s) { "Interrupted" } else { "Streaming" };
        if s == 1500 {
            lines.push(Line::Event(Event::StatusChanged { t: at(s), from: "Streaming".into(), to: "Interrupted".into() }));
        }
        if s == 1530 {
            lines.push(Line::Event(Event::StatusChanged { t: at(s), from: "Interrupted".into(), to: "Streaming".into() }));
            lines.push(Line::Event(Event::NoticeOver { t: at(s), kind: NoticeKind::Interrupted }));
        }
        lines.push(Line::Sample(Sample { t: at(s), status: status.into(), bitrate: 6_000_000, duration: Some(s), cache: Some(0) }));
        if s == 1500 {
            lines.push(Line::Event(Event::NoticeRaised { t: at(s), kind: NoticeKind::Interrupted }));
        }
    }
    Record { header: header("Main"), lines, cut_short: false }
}

/// Two minutes of Streaming, with no cache and no stream length, from a unit with an odd name.
fn odd() -> Record {
    let lines = (0..=120u64)
        .map(|s| Line::Sample(Sample { t: at(s), status: "Streaming".into(), bitrate: 6_000_000, duration: None, cache: None }))
        .collect();
    Record {
        header: Header { product_name: None, software_version: None, ..header(r#"<b onclick="x">Main</b>"#) },
        lines,
        cut_short: true,
    }
}

/// Nothing but the header: Liveperch stopped before the first reading.
fn empty() -> Record {
    Record { header: header("Main"), lines: Vec::new(), cut_short: false }
}

fn every_report() -> Vec<(Lang, String)> {
    let mut out = Vec::new();
    for record in [half_an_hour(), odd(), empty()] {
        for lang in [Lang::En, Lang::Ja] {
            out.push((lang, export::report(&record, lang, 540, MADE, "0.2.0")));
        }
    }
    out
}

#[test]
fn how_to_read_it_is_in_every_report() {
    for (lang, html) in every_report() {
        let heading = if lang == Lang::Ja { "この報告の読み方" } else { "How to read this report" };
        assert!(html.contains(&format!("<h2>{heading}</h2>")), "{lang:?}");
        assert_eq!(export::notes(lang).len(), 5);
        for note in export::notes(lang) {
            assert!(html.contains(&format!("<li>{note}</li>")), "{lang:?}: {note}");
        }
        assert!(html.contains(export::maker(lang)));
    }
}

#[test]
fn the_notes_say_what_the_numbers_do_not() {
    let en = export::notes(Lang::En).join(" ");
    assert!(en.contains("Blackmagic does not define"));
    assert!(en.contains("size of that memory is not published"));
    assert!(en.contains("this PC’s clock"));
    let ja = export::notes(Lang::Ja).join("");
    assert!(ja.contains("Blackmagic は定義していません"));
    assert!(ja.contains("メモリーの大きさは公表されていない"));
    assert!(ja.contains("この PC の時計"));
}

#[test]
fn nothing_is_fetched_when_it_opens() {
    for (_, html) in every_report() {
        // The fonts' licence is a comment (see below); its own web address is text, not fetched.
        let html = html.replace(export::FONT_LICENCE, "");
        assert!(html.contains(r#"<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; font-src data:">"#));
        for never in ["<script", "<link", "<img", "<iframe", "<object", "<embed", "@import", "src=", "href=", "https:"] {
            assert!(!html.contains(never), "{never}");
        }
        // Every url( is a font inside the page or a part of the page itself.
        for (i, _) in html.match_indices("url(") {
            let rest = &html[i + 4..];
            assert!(rest.starts_with("data:font/woff2;base64,") || rest.starts_with("#plot"), "{}", &rest[..20.min(rest.len())]);
        }
        // The only http is the logo's SVG name space, which is a name, not an address to fetch.
        let without = html.replace(r#"xmlns="http://www.w3.org/2000/svg""#, "").replace("http-equiv", "");
        assert!(!without.contains("http"));
    }
}

#[test]
fn the_fonts_licence_goes_with_them() {
    for (_, html) in every_report() {
        let comment = format!("/* The typeface below is IBM Plex Sans (Latin part).\n\n{}*/\n@font-face", export::FONT_LICENCE);
        assert!(html.contains(&comment));
        assert!(export::FONT_LICENCE.contains("SIL Open Font License, Version 1.1"));
    }
}

#[test]
fn the_unit_s_name_is_text() {
    let html = export::report(&odd(), Lang::En, 540, MADE, "0.2.0");
    assert!(html.contains("&lt;b onclick=&quot;x&quot;&gt;Main&lt;/b&gt;"));
    assert!(!html.contains("<b onclick"));
}

#[test]
fn what_was_not_read_is_said() {
    let en = export::report(&odd(), Lang::En, 540, MADE, "0.2.0");
    assert!(en.contains("product name not read"));
    assert!(en.contains("software version not read"));
    assert!(en.contains("The unit did not report it"));
    assert!(en.contains("This unit does not return the cache."));
    assert!(en.contains("The record’s last line was cut off"));
    let ja = export::report(&empty(), Lang::Ja, 540, MADE, "0.2.0");
    assert!(ja.contains("読めた数字がありません。"));
    assert!(ja.contains("記録に何もありません。"));
}

#[test]
fn the_facts_at_the_top() {
    let en = export::report(&half_an_hour(), Lang::En, 540, MADE, "0.2.0");
    assert!(en.contains("Main — Web Presenter HD, software 3.4, 192.0.2.21"));
    assert!(en.contains("4 December 2026, 9:00:00 to 9:30:00 (this PC’s clock, UTC+09:00)"));
    assert!(en.contains("30:00, as the unit reported it at 9:30:00"));
    assert!(en.contains("Made 4 December 2026, 10:02, with Liveperch 0.2.0"));
    let ja = export::report(&half_an_hour(), Lang::Ja, 540, MADE, "0.2.0");
    assert!(ja.contains("Main — Web Presenter HD、ソフトウェア 3.4、192.0.2.21"));
    assert!(ja.contains("2026年12月4日 9:00:00 から 9:30:00 まで（この PC の時計、UTC+09:00）"));
    assert!(ja.contains("30:00（9:30:00 に本体が返した数字）"));
    assert!(ja.contains("2026年12月4日 10:02 に Liveperch 0.2.0 で作りました"));
    // "For" is typed in the browser: empty in the file.
    assert!(ja.contains(r#"<span class="for" contenteditable="true" spellcheck="false" data-hint="ここに宛先を書けます（任意）"></span>"#));
}

#[test]
fn closer_where_something_happened() {
    // Interrupted from 9:25:00 to 9:25:30: two minutes either side.
    let en = export::report(&half_an_hour(), Lang::En, 540, MADE, "0.2.0");
    assert!(en.contains("<h2>Closer</h2>"));
    assert_eq!(en.matches(r#"<section class="graph close">"#).count(), 1);
    assert!(en.contains("9:23:00 to 9:27:30"));
    let ja = export::report(&half_an_hour(), Lang::Ja, 540, MADE, "0.2.0");
    assert!(ja.contains("9:23:00 から 9:27:30 まで"));
    // Nothing happened: no close-up.
    assert!(!export::report(&odd(), Lang::En, 540, MADE, "0.2.0").contains("Closer"));
}

#[test]
fn what_happened_oldest_first() {
    let en = export::report(&half_an_hour(), Lang::En, 540, MADE, "0.2.0");
    let first = en.find("The unit reports Streaming.").unwrap();
    let interrupted = en.find("The unit reports Interrupted.").unwrap();
    let again = en.rfind("The unit reports Streaming.").unwrap();
    assert!(first < interrupted && interrupted < again);
}

#[test]
fn a_record_over_midnight_gives_the_day() {
    let mut record = half_an_hour();
    // Starts at 23:45 in Japan.
    let shift = 14 * 3_600_000 + 45 * 60_000;
    record.header.started_at = WallTime(record.header.started_at.0 + shift);
    for line in &mut record.lines {
        match line {
            Line::Sample(s) => s.t = WallTime(s.t.0 + shift),
            Line::Event(e) => *e = shifted(e, shift),
        }
    }
    let ja = export::report(&record, Lang::Ja, 540, MADE, "0.2.0");
    assert!(ja.contains("2026年12月4日 23:45:00 から 2026年12月5日 0:15:00 まで"));
    assert!(ja.contains("12月5日 0:10:00"));
}

fn shifted(event: &Event, by: u64) -> Event {
    let move_ = |t: WallTime| WallTime(t.0 + by);
    match event.clone() {
        Event::StatusChanged { t, from, to } => Event::StatusChanged { t: move_(t), from, to },
        Event::NoticeRaised { t, kind } => Event::NoticeRaised { t: move_(t), kind },
        Event::NoticeOver { t, kind } => Event::NoticeOver { t: move_(t), kind },
        Event::NotRead { t } => Event::NotRead { t: move_(t) },
        Event::ReadAgain { t } => Event::ReadAgain { t: move_(t) },
        Event::Acknowledged { t, kind } => Event::Acknowledged { t: move_(t), kind },
    }
}
