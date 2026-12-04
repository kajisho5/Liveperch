//! The report (issue #16; approved mock-up docs/design/screens/P11-Report.png, option A): one
//! page for the people the stream is for, to open in a browser and print if they want.
//!
//! - One HTML file that needs nothing else. The fonts for letters and digits are in it, and the
//!   logo and the graphs are drawn in it. Japanese uses the fonts of the computer that opens it.
//!   A `Content-Security-Policy` stops the browser from fetching anything, whatever it holds.
//! - No script. "For" is a field the reader types into in the browser; left empty, it is not
//!   printed.
//! - What it says comes from the record only (`history::history`): the unit, the times, the
//!   graphs, what happened, oldest first. It does not say why anything happened.
//! - "How to read this report" is always in it ([`notes`]): nothing can leave it out.
//! - Where the unit was not read, the graphs are cut and shaded. Nothing is filled in.

use super::Lang;
use crate::history::{self, Happening, History, HistoryPoint, Trend, What};
use crate::record::{NoticeKind, Record, WallTime};
use crate::screen::Tone;
use crate::state::{Line, Mark, STALE_AFTER};
use std::fmt::Write;

/// "How to read this report". Every report has all of these, in this order.
pub fn notes(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::En => &[
            "Bitrate is the number the unit returned. Blackmagic does not define whether it is what the encoder made or what went out over the line.",
            "Cache is how full the unit’s memory is, in %. The size of that memory is not published, so it is not turned into seconds or bytes.",
            "Times are this PC’s clock, not the unit’s.",
            "Where Liveperch could not read the unit, the record is left empty. Nothing is filled in from the readings either side.",
            "This report says only what the unit returned and what happened. It does not say why.",
        ],
        Lang::Ja => &[
            "ビットレートは、本体が返した数字です。エンコーダーが作った量なのか、回線へ出た量なのかを、Blackmagic は定義していません。",
            "キャッシュは、本体のメモリーの使用率（%）です。メモリーの大きさは公表されていないため、秒数や容量には直していません。",
            "時刻は、この PC の時計です。本体の時計ではありません。",
            "Liveperch が本体を読めなかった時間は、空けたままにしています。前後の数字でつないでいません。",
            "この報告には、本体が返した数字と、起きたことだけを書いています。原因は書いていません。",
        ],
    }
}

/// The line at the foot of every report: Liveperch is not Blackmagic's.
pub fn maker(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "Liveperch only reads the unit. It is not made by or connected with Blackmagic Design.",
        Lang::Ja => "Liveperch は本体を読むだけのソフトです。Blackmagic Design とは関係がありません。",
    }
}

struct Words {
    title: &'static str,
    for_: &'static str,
    for_hint: &'static str,
    unit: &'static str,
    recorded: &'static str,
    length: &'static str,
    whole: &'static str,
    closer: &'static str,
    happened: &'static str,
    read: &'static str,
    state: &'static str,
    bitrate: &'static str,
    bitrate_sub: &'static str,
    cache: &'static str,
    cache_sub: &'static str,
    gap: &'static str,
    no_cache: &'static str,
    no_readings: &'static str,
    nothing_happened: &'static str,
    cut_short: &'static str,
}

const EN: Words = Words {
    title: "Stream record",
    for_: "For",
    for_hint: "Type a name here (optional)",
    unit: "Unit",
    recorded: "Recorded",
    length: "Stream length",
    whole: "The whole stream",
    closer: "Closer",
    happened: "What happened",
    read: "How to read this report",
    state: "State",
    bitrate: "Bitrate",
    bitrate_sub: "as the unit reports it",
    cache: "Cache",
    cache_sub: "of the unit’s memory",
    gap: "Not read",
    no_cache: "This unit does not return the cache.",
    no_readings: "Nothing was read.",
    nothing_happened: "Nothing is in the record.",
    cut_short: "The record’s last line was cut off when Liveperch stopped, so it is left out.",
};

const JA: Words = Words {
    title: "配信の記録",
    for_: "宛先",
    for_hint: "ここに宛先を書けます（任意）",
    unit: "本体",
    recorded: "記録",
    length: "配信の時間",
    whole: "配信の全部",
    closer: "詳しく",
    happened: "起きたこと",
    read: "この報告の読み方",
    state: "状態",
    bitrate: "ビットレート",
    bitrate_sub: "本体が返した数字",
    cache: "キャッシュ",
    cache_sub: "本体のメモリーの使用率",
    gap: "読めていない",
    no_cache: "この本体はキャッシュを返しません。",
    no_readings: "読めた数字がありません。",
    nothing_happened: "記録に何もありません。",
    cut_short: "Liveperch が止まったときに、記録の最後の1行が途中で切れたため、その行は入れていません。",
};

fn words(lang: Lang) -> &'static Words {
    match lang {
        Lang::En => &EN,
        Lang::Ja => &JA,
    }
}

// Paper colours. The marks keep the app's colours (DESIGN.md chapter 3); the lines are a little
// darker than AMBER and RED, which are too light to see on white.
const INK: &str = "#14161A";
const MUTE: &str = "#5A5F67";
const FAINT: &str = "#B9BDC4";
const EDGE: &str = "#DADCE0";
const GAP: &str = "#ECEDEF";
const AMBER: &str = "#FFB020";
const ON_AMBER: &str = "#1B1300";
const RED: &str = "#FF4D4D";
const AMBER_LINE: &str = "#E09400";
const RED_LINE: &str = "#E5352F";
const AMBER_FILL: &str = "rgba(255,176,32,.28)";
const RED_FILL: &str = "rgba(255,77,77,.25)";

/// The width of the page's content, in CSS pixels: A4 with 14 mm margins is a little wider.
const WIDTH: f64 = 682.0;
/// Where the time axis starts and how much room is right of it (for the scale).
const LEFT: f64 = 120.0;
const RIGHT: f64 = 56.0;
/// A close-up starts this long before something happened and ends this long after it was over.
const AROUND_MS: u64 = 120_000;

const FONT_400: &[u8] = include_bytes!("../../fonts/ibm-plex-sans-latin-400-normal.woff2");
const FONT_600: &[u8] = include_bytes!("../../fonts/ibm-plex-sans-latin-600-normal.woff2");
/// The characters in the fonts above (Fontsource's "latin" part). Japanese falls to the PC's fonts.
const LATIN: &str = "U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD";
/// The fonts' licence, which the SIL Open Font License asks to go with every copy of them: it is
/// written into the report as a comment beside them (issue #18).
pub const FONT_LICENCE: &str = include_str!("../../fonts/OFL.txt");
const LOGO: &str = include_str!("../../../../assets/logo/logo-on-light.svg");
const LOGO_SIZE: &str = r#"height="256" width="985.0""#;

/// The report for one record. `offset_minutes`: this PC's offset from UTC (Japan: 540).
/// `made_at` and `app_version` are said at the top.
pub fn report(record: &Record, lang: Lang, offset_minutes: i32, made_at: WallTime, app_version: &str) -> String {
    let h = history::history(record);
    let w = words(lang);
    let clock = Clock { offset_ms: i64::from(offset_minutes) * 60_000, lang };
    let spans_days = clock.date(h.from) != clock.date(h.to);
    let ja = lang == Lang::Ja;

    let mut o = String::with_capacity(200_000);
    o.push_str("<!doctype html>\n");
    let _ = write!(o, r#"<html lang="{}"><head><meta charset="utf-8">"#, if ja { "ja" } else { "en" });
    // Nothing is fetched: no script, no file, no font from outside.
    o.push_str(r#"<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; font-src data:">"#);
    o.push_str(r#"<meta name="viewport" content="width=device-width, initial-scale=1">"#);
    let _ = write!(o, "<title>{} — {} — {}</title>", w.title, esc(&h.unit_name), clock.date_text(h.from));
    o.push_str("<style>");
    style(&mut o);
    o.push_str("</style></head><body><main class=\"page\">");

    // The top: the logo, and when and with what the report was made.
    let made = if ja {
        format!("{} {} に Liveperch {} で作りました", clock.date_text(made_at), clock.hm(made_at), esc(app_version))
    } else {
        format!("Made {}, {}, with Liveperch {}", clock.date_text(made_at), clock.hm(made_at), esc(app_version))
    };
    let _ = write!(o, r#"<header class="top"><div class="logo">{}</div><p class="small mute">{made}</p></header>"#, LOGO.replacen(LOGO_SIZE, r#"height="20" width="77""#, 1));
    let _ = write!(o, "<h1>{}</h1>", w.title);

    // The facts.
    o.push_str("<dl>");
    let _ = write!(
        o,
        r#"<div class="fact for-row"><dt>{}</dt><dd><span class="for" contenteditable="true" spellcheck="false" data-hint="{}"></span></dd></div>"#,
        w.for_, w.for_hint
    );
    let _ = write!(o, r#"<div class="fact"><dt>{}</dt><dd>{}</dd></div>"#, w.unit, unit_text(&h, record, lang));
    let _ = write!(o, r#"<div class="fact"><dt>{}</dt><dd>{}</dd></div>"#, w.recorded, recorded_text(&h, &clock, spans_days, offset_minutes));
    let _ = write!(o, r#"<div class="fact"><dt>{}</dt><dd>{}</dd></div>"#, w.length, length_text(record, &clock, spans_days));
    o.push_str("</dl>");

    // The graphs: the whole stream, then closer where something happened.
    let top = bitrate_top(&h);
    let mut ids = 0;
    let _ = write!(o, r#"<h2 class="first">{}</h2><div class="graph">"#, w.whole);
    graph(&mut o, &h, h.from.0, axis_end(&h), false, top, w, &clock, &mut ids);
    o.push_str("</div>");
    let close = close_ups(&h);
    if !close.is_empty() {
        let _ = write!(o, "<h2>{}</h2>", w.closer);
        for (a, b) in close {
            let between = if ja {
                format!("{} から {} まで", clock.time(WallTime(a), spans_days), clock.time(WallTime(b), spans_days))
            } else {
                format!("{} to {}", clock.time(WallTime(a), spans_days), clock.time(WallTime(b), spans_days))
            };
            let _ = write!(o, r#"<section class="graph close"><p class="small mute">{between}</p>"#);
            graph(&mut o, &h, a, b, true, top, w, &clock, &mut ids);
            o.push_str("</section>");
        }
    }

    // What happened, oldest first.
    let _ = write!(o, "<h2>{}</h2>", w.happened);
    if h.happened.is_empty() {
        let _ = write!(o, r#"<p class="mute">{}</p>"#, w.nothing_happened);
    } else {
        o.push_str(r#"<ol class="rows">"#);
        for row in h.happened.iter().rev() {
            let _ = write!(
                o,
                r#"<li><svg width="16" height="16" aria-hidden="true">{}</svg><span class="t">{}</span><span>{}</span></li>"#,
                row.mark.map(|m| mark_shape(m, 8.0, 8.0, 8.0)).unwrap_or_default(),
                clock.time(row.t, spans_days),
                esc(&sentence(lang, row)),
            );
        }
        o.push_str("</ol>");
    }
    if h.cut_short {
        let _ = write!(o, r#"<p class="small mute after">{}</p>"#, w.cut_short);
    }

    // How to read it: always.
    let _ = write!(o, r#"<h2>{}</h2><ul class="notes">"#, w.read);
    for note in notes(lang) {
        let _ = write!(o, "<li>{}</li>", esc(note));
    }
    o.push_str("</ul>");
    let _ = write!(o, r#"<footer class="small mute">{}</footer>"#, esc(maker(lang)));
    o.push_str("</main></body></html>\n");
    o
}

fn style(o: &mut String) {
    let _ = write!(o, "/* The typeface below is IBM Plex Sans (Latin part).\n\n{}*/\n", FONT_LICENCE.replace("*/", "* /"));
    for (weight, bytes) in [(400, FONT_400), (600, FONT_600)] {
        let _ = write!(
            o,
            r#"@font-face{{font-family:"Liveperch Plex";font-weight:{weight};src:url(data:font/woff2;base64,{}) format("woff2");unicode-range:{LATIN}}}"#,
            base64(bytes)
        );
    }
    let _ = write!(
        o,
        r#"
*{{box-sizing:border-box}}
html{{background:#E9EAEC;-webkit-print-color-adjust:exact;print-color-adjust:exact}}
body{{margin:0;color:{INK};font-family:"Liveperch Plex","Yu Gothic UI","Yu Gothic","YuGothic","Hiragino Sans","Hiragino Kaku Gothic ProN","Noto Sans JP","Noto Sans CJK JP",sans-serif;font-size:12.5px;line-height:1.5;text-wrap:pretty;word-break:auto-phrase;-webkit-font-smoothing:antialiased}}
.page{{width:794px;margin:24px auto;padding:56px 56px 40px;background:#fff}}
p{{margin:0}}
h1,h2{{margin:0;font-weight:600}}
h1{{font-size:26px;line-height:1.2;margin-top:30px}}
h2{{font-size:14px;margin-top:30px;break-after:avoid}}
.top{{display:flex;justify-content:space-between;align-items:center}}
.logo{{height:20px}}
.logo svg{{display:block}}
.small{{font-size:11px}}
.mute{{color:{MUTE}}}
dl{{display:grid;grid-template-columns:auto 1fr;column-gap:20px;row-gap:7px;margin:18px 0 0}}
.fact{{display:contents}}
dt{{color:{MUTE}}}
dd{{margin:0}}
.for{{display:inline-block;min-width:240px;border-bottom:1px solid {EDGE};outline:none}}
.for:empty::before{{content:attr(data-hint);color:{FAINT}}}
.graph{{margin-top:8px;break-inside:avoid}}
.graph svg{{display:block;overflow:visible}}
.close{{margin-top:14px}}
.close p{{margin-bottom:2px}}
.rows{{list-style:none;margin:10px 0 0;padding:0}}
.rows li{{display:flex;align-items:center;gap:14px;min-height:34px;padding:6px 0;border-top:1px solid {EDGE};break-inside:avoid}}
.rows li:last-child{{border-bottom:1px solid {EDGE}}}
.rows svg{{flex:none}}
.rows .t{{flex:none;min-width:56px;color:{MUTE};font-variant-numeric:tabular-nums}}
.after{{margin-top:8px}}
.notes{{margin:8px 0 0;padding-left:18px;font-size:11.5px;line-height:1.65}}
.notes li{{margin:0 0 3px}}
footer{{margin-top:22px;padding-top:10px;border-top:1px solid {EDGE}}}
@page{{size:A4;margin:14mm}}
@media print{{
html,body{{background:#fff}}
.page{{width:auto;margin:0;padding:0}}
.for:empty::before{{content:none}}
.for-row:has(.for:empty){{display:none}}
}}
"#
    );
}

/// This PC's clock, at the offset the window gave.
struct Clock {
    offset_ms: i64,
    lang: Lang,
}

impl Clock {
    /// (year, month, day, seconds into the day).
    fn parts(&self, t: WallTime) -> (i64, u32, u32, i64) {
        let local = (t.0 as i64 + self.offset_ms).div_euclid(1000);
        let (days, rest) = (local.div_euclid(86_400), local.rem_euclid(86_400));
        let (y, m, d) = crate::record::civil_from_days(days);
        (y, m, d, rest)
    }

    fn date(&self, t: WallTime) -> (i64, u32, u32) {
        let (y, m, d, _) = self.parts(t);
        (y, m, d)
    }

    /// "4 December 2026" / "2026年12月4日".
    fn date_text(&self, t: WallTime) -> String {
        let (y, m, d) = self.date(t);
        match self.lang {
            Lang::Ja => format!("{y}年{m}月{d}日"),
            Lang::En => format!("{d} {} {y}", MONTHS[(m - 1) as usize]),
        }
    }

    /// "9:41:07"; with the day in front when the record crosses midnight.
    fn time(&self, t: WallTime, with_day: bool) -> String {
        let (_, m, d, s) = self.parts(t);
        let hms = format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60);
        match (with_day, self.lang) {
            (false, _) => hms,
            (true, Lang::Ja) => format!("{m}月{d}日 {hms}"),
            (true, Lang::En) => format!("{d} {} {hms}", &MONTHS[(m - 1) as usize][..3]),
        }
    }

    /// "10:02".
    fn hm(&self, t: WallTime) -> String {
        let (_, _, _, s) = self.parts(t);
        format!("{}:{:02}", s / 3600, s % 3600 / 60)
    }

    /// Seconds into this PC's day, for the time axis.
    fn local_ms(&self, t: u64) -> i64 {
        t as i64 + self.offset_ms
    }
}

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn unit_text(h: &History, record: &Record, lang: Lang) -> String {
    let ja = lang == Lang::Ja;
    let product = match &h.product_name {
        Some(p) => esc(p),
        None => (if ja { "製品名は読めていません" } else { "product name not read" }).into(),
    };
    let software = match &record.header.software_version {
        Some(v) if ja => format!("ソフトウェア {}", esc(v)),
        Some(v) => format!("software {}", esc(v)),
        None => (if ja { "ソフトウェアのバージョンは読めていません" } else { "software version not read" }).into(),
    };
    let sep = if ja { "、" } else { ", " };
    format!("{} — {product}{sep}{software}{sep}{}", esc(&h.unit_name), esc(&h.unit_address))
}

fn recorded_text(h: &History, clock: &Clock, spans_days: bool, offset_minutes: i32) -> String {
    let zone = super::zone_name(offset_minutes);
    let start = clock.time(h.from, false);
    let end = if spans_days { format!("{} {}", clock.date_text(h.to), clock.time(h.to, false)) } else { clock.time(h.to, false) };
    match clock.lang {
        Lang::Ja => format!("{} {start} から {end} まで（この PC の時計、{zone}）", clock.date_text(h.from)),
        Lang::En => format!("{}, {start} to {end} (this PC’s clock, {zone})", clock.date_text(h.from)),
    }
}

/// The stream's length as the unit last reported it, and when.
fn length_text(record: &Record, clock: &Clock, spans_days: bool) -> String {
    let last = record.lines.iter().rev().find_map(|l| match l {
        crate::record::Line::Sample(s) => s.duration.map(|d| (s.t, d)),
        crate::record::Line::Event(_) => None,
    });
    match (last, clock.lang) {
        (Some((t, d)), Lang::Ja) => format!("{}（{} に本体が返した数字）", hms(d), clock.time(t, spans_days)),
        (Some((t, d)), Lang::En) => format!("{}, as the unit reported it at {}", hms(d), clock.time(t, spans_days)),
        (None, Lang::Ja) => "本体が返していません".into(),
        (None, Lang::En) => "The unit did not report it".into(),
    }
}

/// "1:14:10", or "4:05" under an hour (as the main window writes it).
fn hms(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The end of the time axis: at least a minute after the start.
fn axis_end(h: &History) -> u64 {
    h.to.0.max(h.from.0 + 60_000)
}

/// A round top for the bitrate scale (as the main window's graph), from the whole record.
fn bitrate_top(h: &History) -> u64 {
    let max = h.runs.iter().flatten().map(|p| p.bitrate).max().unwrap_or(0);
    if max == 0 {
        return 8_000_000;
    }
    let want = max as f64 * 1.05;
    [2u64, 4, 8, 12, 16, 20, 30, 40, 50, 60, 80, 100, 150, 200]
        .iter()
        .map(|m| m * 1_000_000)
        .find(|s| *s as f64 >= want)
        .unwrap_or_else(|| (want / 50_000_000.0).ceil() as u64 * 50_000_000)
}

/// Where something happened, with [`AROUND_MS`] either side: from a row that is not normal (a
/// notice, a status that needs looking at, not read) until the state line is a white line
/// again, or the record ends. The start of the record is left out: every stream starts with
/// Connecting. Close-ups that touch are joined. A close-up as long as half the record or more is
/// left out: the whole graph shows it as well.
fn close_ups(h: &History) -> Vec<(u64, u64)> {
    let (from, to) = (h.from.0, axis_end(h));
    let points: Vec<&HistoryPoint> = h.runs.iter().flatten().collect();
    let mut windows: Vec<(u64, u64)> = Vec::new();
    for row in h.happened.iter().rev() {
        let trouble = matches!(row.what, What::NotRead)
            || (!matches!(row.what, What::Started { .. })
                && matches!(row.mark, Some(Mark::LookAtThis | Mark::Stopped | Mark::Reconnecting)));
        if !trouble {
            continue;
        }
        let over = points.iter().find(|p| p.t > row.t && p.line == Line::WhiteSolid).map_or(to, |p| p.t.0);
        let window = (row.t.0.saturating_sub(AROUND_MS).max(from), (over + AROUND_MS).min(to));
        match windows.last_mut() {
            Some(last) if window.0 <= last.1 => last.1 = last.1.max(window.1),
            _ => windows.push(window),
        }
    }
    windows.retain(|(a, b)| (b - a) * 2 < to - from);
    windows
}

/// Round steps for the time axis, in minutes: the smallest that puts 8 or fewer in the frame.
const STEPS: [u64; 14] = [1, 2, 3, 5, 10, 15, 20, 30, 60, 120, 180, 240, 360, 720];

/// One graph, from `a` to `b` (ms): the state line, the bitrate and the cache on one time axis.
#[allow(clippy::too_many_arguments)]
fn graph(o: &mut String, h: &History, a: u64, b: u64, small: bool, top_bps: u64, w: &Words, clock: &Clock, ids: &mut u32) {
    let (top, state_y, b_top, b_bot, c_top, c_bot, bottom) =
        if small { (22.0, 48.0, 76.0, 124.0, 146.0, 194.0, 202.0) } else { (22.0, 56.0, 92.0, 168.0, 196.0, 262.0, 272.0) };
    let (x0, x1) = (LEFT, WIDTH - RIGHT);
    let span = (b - a).max(1) as f64;
    let x_of = |t: u64| x0 + (t as f64 - a as f64) / span * (x1 - x0);
    let b_of = |bps: u64| b_bot - (bps as f64 / top_bps as f64).min(1.0) * (b_bot - b_top);
    let c_of = |c: u64| c_bot - (c.min(100) as f64 / 100.0) * (c_bot - c_top);
    *ids += 1;
    let clip = format!("plot{ids}");

    let _ = write!(o, r#"<svg width="{WIDTH}" height="{}" role="img" aria-label="{}, {}, {}">"#, bottom + 18.0, w.state, w.bitrate, w.cache);
    let _ = write!(o, r#"<clipPath id="{clip}"><rect x="{x0}" y="0" width="{}" height="{bottom}"/></clipPath>"#, x1 - x0);

    // Not read: shaded, nothing drawn. Before the first reading, between runs, after the last.
    let mut gaps = Vec::new();
    let mut before = h.from.0;
    for run in &h.runs {
        let (first, last) = (run[0].t.0, run[run.len() - 1].t.0);
        if first > before && first - before >= STALE_AFTER.as_millis() as u64 {
            gaps.push((before, first));
        }
        before = before.max(last);
    }
    if h.to.0 > before && h.to.0 - before >= STALE_AFTER.as_millis() as u64 {
        gaps.push((before, h.to.0));
    }
    for &(ga, gb) in gaps.iter().filter(|(ga, gb)| *gb > a && *ga < b) {
        let (gx0, gx1) = (x_of(ga.max(a)), x_of(gb.min(b)));
        let _ = write!(o, r#"<rect x="{gx0:.1}" y="{}" width="{:.1}" height="{}" fill="{GAP}"/>"#, top + 6.0, (gx1 - gx0).max(1.5), bottom - top - 6.0);
        if gx1 - gx0 >= 44.0 {
            let _ = write!(o, r#"<text x="{:.1}" y="{}" font-size="10" fill="{MUTE}" text-anchor="middle">{}</text>"#, (gx0 + gx1) / 2.0, bottom + 14.0, w.gap);
        }
    }

    // The time axis.
    let minutes = span / 60_000.0;
    let step = STEPS.iter().copied().find(|s| minutes / *s as f64 <= 8.0).unwrap_or(720) as i64 * 60_000;
    let first = (clock.local_ms(a) + step - 1).div_euclid(step) * step - clock.offset_ms;
    let mut t = first;
    while t <= b as i64 {
        let x = x_of(t as u64);
        let (_, _, _, s) = clock.parts(WallTime(t as u64));
        let _ = write!(
            o,
            r#"<line x1="{x:.1}" y1="{}" x2="{x:.1}" y2="{bottom}" stroke="{EDGE}"/><text x="{x:.1}" y="{}" font-size="11" fill="{MUTE}" text-anchor="middle">{}:{:02}</text>"#,
            top + 6.0,
            top - 2.0,
            s / 3600,
            s % 3600 / 60
        );
        t += step;
    }

    // Names on the left, scales on the right.
    let _ = write!(o, r#"<text x="0" y="{}" font-size="12.5" font-weight="600" fill="{INK}">{}</text>"#, state_y + 4.0, w.state);
    for (y, name, sub) in [(b_top, w.bitrate, w.bitrate_sub), (c_top, w.cache, w.cache_sub)] {
        let _ = write!(
            o,
            r#"<text x="0" y="{}" font-size="12.5" font-weight="600" fill="{INK}">{name}</text><text x="0" y="{}" font-size="10.5" fill="{MUTE}">{sub}</text>"#,
            y + 12.0,
            y + 27.0
        );
    }
    for (y, label) in [(b_top, format!("{} Mbps", top_bps / 1_000_000)), (b_bot, "0".into()), (c_top, "100 %".into()), (c_bot, "0".into())] {
        let _ = write!(o, r#"<text x="{}" y="{}" font-size="10.5" fill="{MUTE}">{label}</text>"#, x1 + 8.0, y + 4.0);
    }
    for y in [b_bot, c_bot] {
        let _ = write!(o, r#"<line x1="{x0}" y1="{y}" x2="{x1}" y2="{y}" stroke="{EDGE}"/>"#);
    }

    // The readings, inside the frame (with one either side, cut at its edge).
    let _ = write!(o, r#"<g clip-path="url(#{clip})">"#);
    for run in &h.runs {
        let start = run.iter().position(|p| p.t.0 >= a).map_or(run.len(), |i| i.saturating_sub(1));
        let end = run.iter().rposition(|p| p.t.0 <= b).map_or(0, |i| (i + 2).min(run.len()));
        if start >= end {
            continue;
        }
        let run = &run[start..end];

        // The state line: neighbouring seconds of one look, as one stretch.
        let mut stretches: Vec<(u64, u64, Line)> = Vec::new();
        for pair in run.windows(2) {
            let (p, q) = (pair[0], pair[1]);
            match stretches.last_mut() {
                Some(last) if last.2 == q.line && last.1 == p.t.0 => last.1 = q.t.0,
                _ => stretches.push((p.t.0, q.t.0, q.line)),
            }
        }
        for (sa, sb, line) in stretches {
            let style = match line {
                Line::WhiteSolid => format!(r#"stroke="{INK}" stroke-width="2.5""#),
                Line::AmberDashed => format!(r#"stroke="{AMBER_LINE}" stroke-width="2.5" stroke-dasharray="5 3""#),
                Line::RedDashed => format!(r#"stroke="{RED_LINE}" stroke-width="2.5" stroke-dasharray="5 3""#),
                Line::Dotted => format!(r#"stroke="{FAINT}" stroke-width="2" stroke-dasharray="2 4" stroke-linecap="round""#),
            };
            let _ = write!(o, r#"<line x1="{:.1}" y1="{state_y}" x2="{:.1}" y2="{state_y}" {style}/>"#, x_of(sa), x_of(sb));
        }

        // The bitrate.
        let line = thin(run.iter().map(|p| (x_of(p.t.0), b_of(p.bitrate))).collect());
        if line.len() > 1 {
            let _ = write!(o, r#"<polyline points="{}" fill="none" stroke="{INK}" stroke-width="1.4" stroke-linejoin="round"/>"#, points(&line));
        }

        // The cache, in stretches of one colour: each segment takes the colour of its later reading.
        let mut parts: Vec<(Tone, Vec<&HistoryPoint>)> = Vec::new();
        for pair in run.windows(2) {
            let (p, q) = (&pair[0], &pair[1]);
            if p.cache.is_none() || q.cache.is_none() {
                continue;
            }
            match parts.last_mut() {
                Some((tone, pts)) if *tone == q.tone && pts.last().is_some_and(|l| l.t == p.t) => pts.push(q),
                _ => parts.push((q.tone, vec![p, q])),
            }
        }
        for (tone, pts) in parts {
            let line = thin(pts.iter().map(|p| (x_of(p.t.0), c_of(p.cache.unwrap_or(0)))).collect());
            let (stroke, fill) = match tone {
                Tone::Plain => (INK, None),
                Tone::Amber => (AMBER_LINE, Some(AMBER_FILL)),
                Tone::Red => (RED_LINE, Some(RED_FILL)),
            };
            if let Some(fill) = fill {
                let (fx, lx) = (line[0].0, line[line.len() - 1].0);
                let _ = write!(o, r#"<polygon points="{} {lx:.1},{c_bot} {fx:.1},{c_bot}" fill="{fill}"/>"#, points(&line));
            }
            let _ = write!(o, r#"<polyline points="{}" fill="none" stroke="{stroke}" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"/>"#, points(&line));
        }
    }
    o.push_str("</g>");
    if h.runs.is_empty() {
        let _ = write!(o, r#"<text x="{}" y="{}" font-size="11" fill="{MUTE}">{}</text>"#, x0 + 8.0, b_bot - 8.0, w.no_readings);
    } else if !h.runs.iter().flatten().any(|p| p.cache.is_some()) {
        let _ = write!(o, r#"<text x="{}" y="{}" font-size="11" fill="{MUTE}">{}</text>"#, x0 + 8.0, c_bot - 8.0, w.no_cache);
    }

    // The marks, on the state line. Marks closer than a mark's width: the most urgent stands.
    let mut placed: Vec<(f64, Mark)> = Vec::new();
    for m in h.marks.iter().filter(|m| m.t.0 >= a && m.t.0 <= b) {
        let x = x_of(m.t.0);
        match placed.last_mut() {
            Some(last) if x - last.0 < 15.0 => {
                if weight(m.mark) > weight(last.1) {
                    last.1 = m.mark;
                }
            }
            _ => placed.push((x, m.mark)),
        }
    }
    for (x, mark) in placed {
        o.push_str(&mark_shape(mark, x, state_y, 7.0));
    }
    o.push_str("</svg>");
}

fn weight(mark: Mark) -> u8 {
    match mark {
        Mark::NotYet => 0,
        Mark::Normal => 1,
        Mark::Reconnecting | Mark::LookAtThis => 2,
        Mark::Stopped => 3,
    }
}

/// At most four points a pixel column (the first, the lowest, the highest, the last), in their
/// order. Every high and low stays: nothing is averaged.
fn thin(line: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(line.len().min(4 * WIDTH as usize));
    let mut i = 0;
    while i < line.len() {
        let column = line[i].0.floor();
        let mut j = i;
        while j < line.len() && line[j].0.floor() == column {
            j += 1;
        }
        let group = &line[i..j];
        let (mut lo, mut hi) = (0, 0);
        for (k, p) in group.iter().enumerate() {
            if p.1 < group[lo].1 {
                lo = k;
            }
            if p.1 > group[hi].1 {
                hi = k;
            }
        }
        let mut keep = [0, lo, hi, group.len() - 1];
        keep.sort_unstable();
        let mut last = usize::MAX;
        for k in keep {
            if k != last {
                out.push(group[k]);
                last = k;
            }
        }
        i = j;
    }
    out
}

fn points(line: &[(f64, f64)]) -> String {
    let mut s = String::with_capacity(line.len() * 12);
    for (i, (x, y)) in line.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        let _ = write!(s, "{x:.1},{y:.1}");
    }
    s
}

/// The five marks of DESIGN.md chapter 6, centred on (cx, cy), as src/parts/Marks.tsx draws
/// them, on white.
fn mark_shape(mark: Mark, cx: f64, cy: f64, r: f64) -> String {
    let s = r / 12.0;
    match mark {
        Mark::Normal => format!(
            r##"<circle cx="{cx:.1}" cy="{cy}" r="{:.1}" fill="#fff" stroke="{INK}" stroke-width="1.6"/><path d="M{:.1} {cy} L{:.1} {:.1} L{:.1} {:.1}" fill="none" stroke="{INK}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"##,
            r - 0.8,
            cx - 5.0 * s,
            cx - 1.5 * s,
            cy + 3.5 * s,
            cx + 5.5 * s,
            cy - 4.0 * s
        ),
        Mark::LookAtThis => format!(
            r##"<circle cx="{cx:.1}" cy="{cy}" r="{r}" fill="{AMBER}"/><line x1="{cx:.1}" y1="{:.1}" x2="{cx:.1}" y2="{:.1}" stroke="{ON_AMBER}" stroke-width="{:.1}" stroke-linecap="round"/><circle cx="{cx:.1}" cy="{:.1}" r="{:.1}" fill="{ON_AMBER}"/>"##,
            cy - 6.0 * s,
            cy + 1.5 * s,
            2.6 * s,
            cy + 5.5 * s,
            1.5 * s
        ),
        Mark::Stopped => {
            let d = 4.5 * s;
            format!(
                r##"<circle cx="{cx:.1}" cy="{cy}" r="{r}" fill="{RED}"/><path d="M{:.1} {:.1} L{:.1} {:.1} M{:.1} {:.1} L{:.1} {:.1}" stroke="#fff" stroke-width="{:.1}" stroke-linecap="round"/>"##,
                cx - d,
                cy - d,
                cx + d,
                cy + d,
                cx + d,
                cy - d,
                cx - d,
                cy + d,
                2.4 * s
            )
        }
        Mark::Reconnecting => format!(
            r##"<circle cx="{cx:.1}" cy="{cy}" r="{r}" fill="{AMBER}"/><g fill="none" stroke="{ON_AMBER}" stroke-width="{w:.1}" stroke-linecap="round" stroke-linejoin="round"><path d="M{:.1} {:.1} A{:.1} {:.1} 0 0 0 {:.1} {:.1}"/><path d="M{:.1} {:.1} L{:.1} {:.1} L{:.1} {:.1}"/><path d="M{:.1} {:.1} A{:.1} {:.1} 0 0 0 {:.1} {:.1}"/><path d="M{:.1} {:.1} L{:.1} {:.1} L{:.1} {:.1}"/></g>"##,
            cx + 5.0 * s,
            cy - 2.0 * s,
            5.5 * s,
            5.5 * s,
            cx - 4.5 * s,
            cy - 3.0 * s,
            cx + 6.5 * s,
            cy - 6.0 * s,
            cx + 5.5 * s,
            cy - 1.5 * s,
            cx + 1.5 * s,
            cy - 3.0 * s,
            cx - 5.0 * s,
            cy + 2.0 * s,
            5.5 * s,
            5.5 * s,
            cx + 4.5 * s,
            cy + 3.0 * s,
            cx - 6.5 * s,
            cy + 6.0 * s,
            cx - 5.5 * s,
            cy + 1.5 * s,
            cx - 1.5 * s,
            cy + 3.0 * s,
            w = 2.0 * s
        ),
        Mark::NotYet => format!(
            r##"<circle cx="{cx:.1}" cy="{cy}" r="{:.1}" fill="#fff" stroke="{FAINT}" stroke-width="1.6" stroke-dasharray="3 2.5"/>"##,
            r - 0.8
        ),
    }
}

/// One row's sentence: the same words as the record screen (src/recordText.ts).
fn sentence(lang: Lang, h: &Happening) -> String {
    let ja = lang == Lang::Ja;
    match &h.what {
        What::Started { word } => reports(ja, word),
        What::Status { word, cache, then } => reports(ja, word) + &cache_sentence(ja, *cache, *then),
        What::CacheRose { from, to, over_ms } => {
            if ja {
                format!("キャッシュが増え始めました。{}で {from} % から {to} % へ。", span(ja, *over_ms))
            } else {
                format!("The cache started to fill. {from} % to {to} % in {}.", span(ja, *over_ms))
            }
        }
        What::Notice { notice, cache, .. } => notice_sentence(ja, *notice).to_owned() + &cache_sentence(ja, *cache, None),
        What::NotRead => (if ja { "Liveperch から本体を読めなくなりました。" } else { "Liveperch could not read the unit from here." }).into(),
        What::ReadAgain { word: None } => (if ja { "本体をまた読めるようになりました。" } else { "Liveperch reads the unit again." }).into(),
        What::ReadAgain { word: Some(word) } => {
            if ja {
                format!("本体をまた読めるようになりました。本体の状態は {word} です。")
            } else {
                format!("Liveperch reads the unit again. It reports {word}.")
            }
        }
        What::Acknowledged => (if ja { "「確認した」を押しました。" } else { "“I have seen this” was pressed." }).into(),
    }
}

fn reports(ja: bool, word: &str) -> String {
    if ja {
        format!("本体の状態が {word} になりました。")
    } else {
        format!("The unit reports {word}.")
    }
}

fn cache_sentence(ja: bool, cache: Option<u64>, then: Option<Trend>) -> String {
    let Some(c) = cache else { return String::new() };
    match (ja, then) {
        (true, Some(Trend::Rising)) => format!("キャッシュは {c} % で、そのあと増えました。"),
        (true, Some(Trend::GoingDown)) => format!("キャッシュは {c} % で、そのあと減りました。"),
        (true, None) => format!("キャッシュは {c} % です。"),
        (false, Some(Trend::Rising)) => format!(" Cache {c} %, then rising."),
        (false, Some(Trend::GoingDown)) => format!(" Cache {c} %, then going down."),
        (false, None) => format!(" Cache {c} %."),
    }
}

fn notice_sentence(ja: bool, notice: NoticeKind) -> &'static str {
    match (notice, ja) {
        (NoticeKind::CacheRose, true) => "キャッシュが増え始めました。",
        (NoticeKind::CacheStayedHigh, true) => "キャッシュが高いまま続きました。",
        (NoticeKind::Interrupted, true) => "本体の状態が Interrupted になりました。",
        (NoticeKind::CacheVeryHigh, true) => "キャッシュがとても高くなりました。",
        (NoticeKind::CacheFillingFast, true) => "この増え方が続くと、キャッシュがすぐ満杯になります。",
        (NoticeKind::NotReadWhileStreaming, true) => "配信中に、本体を読めなくなりました。",
        (NoticeKind::CacheRose, false) => "The cache started to fill.",
        (NoticeKind::CacheStayedHigh, false) => "The cache stayed high.",
        (NoticeKind::Interrupted, false) => "The unit reports Interrupted.",
        (NoticeKind::CacheVeryHigh, false) => "The cache is very high.",
        (NoticeKind::CacheFillingFast, false) => "At this rate the cache is full soon.",
        (NoticeKind::NotReadWhileStreaming, false) => "The unit could not be read while it was streaming.",
    }
}

/// "38 s", "1 min 40 s" / "38秒", "1分40秒" (src/text.ts `span`).
fn span(ja: bool, ms: u64) -> String {
    let s = (ms + 500) / 1000;
    let (m, rest) = (s / 60, s % 60);
    match (ja, m > 0, rest > 0) {
        (true, true, true) => format!("{m}分{rest}秒"),
        (true, true, false) => format!("{m}分"),
        (true, false, _) => format!("{rest}秒"),
        (false, true, true) => format!("{m} min {rest} s"),
        (false, true, false) => format!("{m} min"),
        (false, false, _) => format!("{rest} s"),
    }
}

/// Text for HTML: the unit's words and names can hold anything.
fn esc(text: &str) -> String {
    let mut s = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\'' => s.push_str("&#39;"),
            c => s.push(c),
        }
    }
    s
}

/// Base64 (RFC 4648), for the fonts inside the page.
fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = u32::from(chunk[0]) << 16 | u32::from(*chunk.get(1).unwrap_or(&0)) << 8 | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(TABLE[(n >> 18 & 63) as usize] as char);
        out.push(TABLE[(n >> 12 & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6 & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_as_rfc_4648() {
        for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64(plain.as_bytes()), coded);
        }
    }

    #[test]
    fn the_logo_is_sized() {
        assert!(LOGO.contains(LOGO_SIZE), "assets/logo/logo-on-light.svg changed its size: change LOGO_SIZE");
    }

    #[test]
    fn text_is_escaped() {
        assert_eq!(esc(r#"<b a="1">&'"#), "&lt;b a=&quot;1&quot;&gt;&amp;&#39;");
    }

    #[test]
    fn spans() {
        assert_eq!(span(true, 48_000), "48秒");
        assert_eq!(span(true, 100_000), "1分40秒");
        assert_eq!(span(false, 120_000), "2 min");
        assert_eq!(span(false, 48_400), "48 s");
    }

    #[test]
    fn thin_keeps_every_high_and_low() {
        let line: Vec<(f64, f64)> = (0..100).map(|i| (10.0 + i as f64 / 100.0, if i == 37 { 1.0 } else if i == 60 { 99.0 } else { 50.0 })).collect();
        let kept = thin(line);
        assert_eq!(kept, vec![(10.0, 50.0), (10.37, 1.0), (10.6, 99.0), (10.99, 50.0)]);
    }
}
