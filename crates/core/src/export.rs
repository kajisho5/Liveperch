//! Writing a record out (docs/design.ja.md chapter 8): CSV, for a spreadsheet (issue #15), and
//! the report, for the people the stream is for ([`report`], issue #16).
//!
//! The CSV:
//! - One row a reading and one row an event, in the record's order. The first row names each
//!   column and its unit.
//! - A time when the unit was not read has no rows: nothing is filled in.
//! - Numbers are as the unit returned them: not rounded, not smoothed.
//! - Times are this PC's clock, to the millisecond. Each row has the time at the offset from UTC that the window
//!   gives (this PC's offset when the CSV is made, named in the column), and the time in UTC.
//! - UTF-8 with a byte order mark and CRLF line ends, so that spreadsheet software opens the
//!   Japanese text as it is.
//! - Only this record goes in: no settings, no other stream.

use crate::record::{Event, Line, NoticeKind, Record, WallTime};
use crate::alert::Level;

mod report;
pub use report::{maker, notes, report, FONT_LICENCE};

/// The language of the column names and the events. The unit's words are never translated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    En,
    Ja,
}

/// The record as CSV. `offset_minutes`: this PC's offset from UTC (Japan: 540).
pub fn csv(record: &Record, lang: Lang, offset_minutes: i32) -> String {
    let ja = lang == Lang::Ja;
    let zone = zone_name(offset_minutes);
    let head: [String; 7] = if ja {
        [
            format!("時刻（この PC の時計、{zone}）"),
            "時刻（UTC）".into(),
            "状態（本体の言葉）".into(),
            "ビットレート（bps、本体が返した数字）".into(),
            "キャッシュ（%、本体のメモリーの使用率）".into(),
            "配信の時間（秒、本体が返した数字）".into(),
            "出来事".into(),
        ]
    } else {
        [
            format!("Time (this PC's clock, {zone})"),
            "Time (UTC)".into(),
            "Status (the unit's word)".into(),
            "Bitrate (bps, as the unit reports it)".into(),
            "Cache (%, of the unit's memory)".into(),
            "Stream length (s, as the unit reports it)".into(),
            "Event".into(),
        ]
    };
    let mut out = String::from("\u{feff}");
    row(&mut out, &head);
    for line in &record.lines {
        let (t, fields) = match line {
            Line::Sample(s) => (
                s.t,
                [
                    s.status.clone(),
                    s.bitrate.to_string(),
                    s.cache.map(|c| c.to_string()).unwrap_or_default(),
                    s.duration.map(|d| d.to_string()).unwrap_or_default(),
                    String::new(),
                ],
            ),
            Line::Event(e) => (e.t(), [String::new(), String::new(), String::new(), String::new(), event_text(e, ja)]),
        };
        let [status, bitrate, cache, duration, event] = fields;
        row(&mut out, &[time(t, offset_minutes), time(t, 0), status, bitrate, cache, duration, event]);
    }
    out
}

fn event_text(event: &Event, ja: bool) -> String {
    match event {
        Event::StatusChanged { from, to, .. } => {
            if ja {
                format!("状態が変わった：{from} → {to}")
            } else {
                format!("Status changed: {from} → {to}")
            }
        }
        Event::NotRead { .. } => (if ja { "ここから読めなくなった" } else { "Not read from here" }).into(),
        Event::ReadAgain { .. } => (if ja { "また読めるようになった" } else { "Read again" }).into(),
        Event::NoticeRaised { kind, .. } => {
            let level = match (kind.level(), ja) {
                (Level::LookAtThis, true) => "見てほしい",
                (Level::RightNow, true) => "いますぐ",
                (Level::LookAtThis, false) => "Look at this",
                (Level::RightNow, false) => "Right now",
            };
            if ja {
                format!("知らせが出た（{level}）：{}", notice_name(*kind, ja))
            } else {
                format!("Notice raised ({level}): {}", notice_name(*kind, ja))
            }
        }
        Event::NoticeOver { kind, .. } => {
            if ja {
                format!("知らせが戻った：{}", notice_name(*kind, ja))
            } else {
                format!("Notice over: {}", notice_name(*kind, ja))
            }
        }
        Event::Acknowledged { kind, .. } => {
            if ja {
                format!("「確認した」を押した：{}", notice_name(*kind, ja))
            } else {
                format!("“I have seen this” pressed: {}", notice_name(*kind, ja))
            }
        }
    }
}

fn notice_name(kind: NoticeKind, ja: bool) -> &'static str {
    match (kind, ja) {
        (NoticeKind::CacheRose, true) => "キャッシュが増えた",
        (NoticeKind::CacheStayedHigh, true) => "キャッシュが高いまま続いた",
        (NoticeKind::Interrupted, true) => "本体が Interrupted を返した",
        (NoticeKind::CacheVeryHigh, true) => "キャッシュがとても高い",
        (NoticeKind::CacheFillingFast, true) => "この増え方が続くと、キャッシュがすぐ満杯になる",
        (NoticeKind::NotReadWhileStreaming, true) => "配信中に読めなくなった",
        (NoticeKind::CacheRose, false) => "the cache rose",
        (NoticeKind::CacheStayedHigh, false) => "the cache stayed high",
        (NoticeKind::Interrupted, false) => "the unit reports Interrupted",
        (NoticeKind::CacheVeryHigh, false) => "the cache is very high",
        (NoticeKind::CacheFillingFast, false) => "at this rate the cache is full soon",
        (NoticeKind::NotReadWhileStreaming, false) => "not read while streaming",
    }
}

/// `UTC+09:00`.
fn zone_name(offset_minutes: i32) -> String {
    let sign = if offset_minutes < 0 { '-' } else { '+' };
    let m = offset_minutes.unsigned_abs();
    format!("UTC{sign}{:02}:{:02}", m / 60, m % 60)
}

/// `2026-12-04 09:41:07.250`, at the offset. To the millisecond, as recorded: two readings a
/// little less than a second apart can fall in the same second.
fn time(t: WallTime, offset_minutes: i32) -> String {
    let secs = (t.0 / 1000) as i64 + i64::from(offset_minutes) * 60;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = crate::record::civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}.{:03}", rest / 3600, rest % 3600 / 60, rest % 60, t.0 % 1000)
}

/// `2026-12-04 09:41:07 UTC+09:00`: a time for a person to read, with its offset.
pub fn wall_text(t: WallTime, offset_minutes: i32) -> String {
    let full = time(t, offset_minutes);
    format!("{} {}", &full[..19], zone_name(offset_minutes))
}

/// One CSV row (RFC 4180), with CRLF.
fn row(out: &mut String, fields: &[String]) {
    for (i, field) in fields.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&cell(field));
    }
    out.push_str("\r\n");
}

/// A field, quoted when it holds a comma, a quote or a line end. A field a spreadsheet would
/// run as a formula (a unit's unknown word starting with `=`, `+`, `-` or `@`) gets a leading
/// `'`, so it is shown as text, never run.
fn cell(field: &str) -> String {
    let field = if field.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{field}") } else { field.to_owned() };
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_zones() {
        // 2026-12-04 00:41:07 UTC.
        let t = WallTime(1_796_344_867_000);
        assert_eq!(time(t, 0), "2026-12-04 00:41:07.000");
        assert_eq!(time(t, 540), "2026-12-04 09:41:07.000");
        assert_eq!(time(t, -300), "2026-12-03 19:41:07.000");
        assert_eq!(time(WallTime(t.0 + 250), 540), "2026-12-04 09:41:07.250");
        assert_eq!(zone_name(540), "UTC+09:00");
        assert_eq!(zone_name(-210), "UTC-03:30");
    }

    #[test]
    fn cells_are_quoted_and_never_formulas() {
        assert_eq!(cell("Streaming"), "Streaming");
        assert_eq!(cell("a,b"), "\"a,b\"");
        assert_eq!(cell("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(cell("=1+1"), "'=1+1");
        assert_eq!(cell("@SUM(A1)"), "'@SUM(A1)");
    }
}
