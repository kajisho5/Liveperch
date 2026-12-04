//! The record screen (issue #15; mock-up docs/design/screens/P6-Record.png): one stream's
//! record, from its start to its last line, as the window draws it.
//!
//! - The state line and the cache are drawn from the record's readings. Where the unit was not
//!   read, the runs are cut and nothing is drawn (`record::range`): numbers are never joined
//!   across a gap, and never smoothed.
//! - The colour of each second is worked out again from the record, with the same rules as the
//!   main window: the unit's status (chapter 7.1) and the notices on at that second.
//! - "What happened" lists the record's events, newest first. A notice raised by a status change
//!   in the same second (Interrupted) is one row, not two. The end of a notice is not listed:
//!   the state line shows it.

use crate::alert::Level;
use crate::record::{self, Event, Line as RecordLine, NoticeKind, Piece, Record, Sample, WallTime};
use crate::reading::UnitStatus;
use crate::screen::{Road, Tone};
use crate::state::{self, Line, Mark};
use serde::Serialize;
use std::collections::BTreeSet;

/// How far after an event "then rising" or "then going down" looks.
const TREND_AFTER_MS: u64 = 10_000;
/// How far before "the cache rose" the lowest cache is looked for: the rule's window (alert.rs).
const ROSE_WINDOW_MS: u64 = 30_000;

/// One reading on the record screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HistoryPoint {
    pub t: WallTime,
    /// As the unit returned it, in bits per second (the report draws it, issue #16).
    pub bitrate: u64,
    pub cache: Option<u64>,
    /// The state line's look at this second.
    pub line: Line,
    /// The cache's colour at this second.
    pub tone: Tone,
}

/// A mark on the state line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HistoryMark {
    pub t: WallTime,
    pub mark: Mark,
}

/// Where the cache went in the seconds after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trend {
    Rising,
    GoingDown,
}

/// What happened, for one row of the list. The sentence is written by the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum What {
    /// The record starts: the unit's word at its first reading (untranslated).
    Started { word: String },
    /// The unit reported this word (untranslated).
    Status { word: String, cache: Option<u64>, then: Option<Trend> },
    /// "The cache started to fill": from the lowest cache in the rule's window to the cache at
    /// the notice, and how long that took.
    CacheRose { from: u64, to: u64, over_ms: u64 },
    /// Another notice was raised.
    Notice { notice: NoticeKind, level: Level, cache: Option<u64> },
    /// Liveperch could not read the unit from here.
    NotRead,
    /// Liveperch read the unit again.
    ReadAgain { word: Option<String> },
    /// The person pressed "I have seen this".
    Acknowledged,
}

/// One row of "What happened".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Happening {
    pub t: WallTime,
    /// The row's mark, and the colour of its sentence. None: no mark (a press of a button).
    pub mark: Option<Mark>,
    pub what: What,
}

/// What the record screen shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct History {
    pub unit_name: String,
    pub unit_address: String,
    pub product_name: Option<String>,
    /// The record's start, and its last line (the end of the time axis).
    pub from: WallTime,
    pub to: WallTime,
    /// Unbroken runs of readings, oldest first. Between two runs the unit was not read.
    pub runs: Vec<Vec<HistoryPoint>>,
    pub marks: Vec<HistoryMark>,
    /// Newest first.
    pub happened: Vec<Happening>,
    /// The record's last line was cut (Liveperch stopped while writing it). It is left out.
    pub cut_short: bool,
}

/// What the state was at a moment, worked out from the record's lines up to it.
#[derive(Debug, Clone, Default)]
struct Replay {
    status: Option<UnitStatus>,
    on: BTreeSet<NoticeKind>,
}

impl Replay {
    fn apply(&mut self, line: &RecordLine) {
        match line {
            RecordLine::Sample(sample) => self.status = Some(UnitStatus::from_word(&sample.status)),
            RecordLine::Event(Event::StatusChanged { to, .. }) => self.status = Some(UnitStatus::from_word(to)),
            RecordLine::Event(Event::NoticeRaised { kind, .. }) => {
                self.on.insert(*kind);
            }
            RecordLine::Event(Event::NoticeOver { kind, .. }) => {
                self.on.remove(kind);
            }
            RecordLine::Event(_) => {}
        }
    }

    fn level(&self) -> Option<Level> {
        self.on.iter().map(|k| k.level()).max()
    }

    /// The road at this moment, as the main window would have drawn it.
    fn road(&self) -> Road {
        match &self.status {
            Some(status) => Road::read(state::of_status(status), *status != UnitStatus::Idle, self.level()),
            None => Road::NOT_READ,
        }
    }
}

/// The record screen for one record.
pub fn history(record: &Record) -> History {
    let header = &record.header;
    let samples: Vec<&Sample> = record
        .lines
        .iter()
        .filter_map(|l| match l {
            RecordLine::Sample(s) => Some(s),
            RecordLine::Event(_) => None,
        })
        .collect();
    let last_t = record.lines.iter().map(line_t).max().unwrap_or(header.started_at);
    let to = last_t.max(header.started_at);

    // The road at each reading, replaying the lines in order.
    let mut replay = Replay::default();
    let mut points = std::collections::HashMap::new();
    for line in &record.lines {
        replay.apply(line);
        if let RecordLine::Sample(sample) = line {
            let road = replay.road();
            points.insert(sample.t, HistoryPoint { t: sample.t, bitrate: sample.bitrate, cache: sample.cache, line: road.out, tone: road.tone });
        }
    }
    let runs = record::range(record, header.started_at, to)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Read(run) => Some(run.iter().filter_map(|s| points.get(&s.t).copied()).collect::<Vec<_>>()),
            Piece::NotRead { .. } => None,
        })
        .filter(|run: &Vec<HistoryPoint>| !run.is_empty())
        .collect();

    let happened = happenings(record, &samples);
    let marks = happened.iter().filter_map(|h| h.mark.map(|mark| HistoryMark { t: h.t, mark })).collect();
    History {
        unit_name: header.unit_name.clone(),
        unit_address: header.unit_address.clone(),
        product_name: header.product_name.clone(),
        from: header.started_at,
        to,
        runs,
        marks,
        happened: happened.into_iter().rev().collect(),
        cut_short: record.cut_short,
    }
}

fn line_t(line: &RecordLine) -> WallTime {
    match line {
        RecordLine::Sample(s) => s.t,
        RecordLine::Event(e) => e.t(),
    }
}

/// The rows of "What happened", oldest first.
fn happenings(record: &Record, samples: &[&Sample]) -> Vec<Happening> {
    let mut out = Vec::new();
    // The status at the start: the first reading.
    if let Some(first) = samples.first() {
        out.push(Happening {
            t: first.t,
            mark: Some(state::of_status(&UnitStatus::from_word(&first.status)).0),
            what: What::Started { word: first.status.clone() },
        });
    }
    let mut word: Option<String> = samples.first().map(|s| s.status.clone());
    for line in &record.lines {
        let RecordLine::Event(event) = line else {
            if let RecordLine::Sample(s) = line {
                word = Some(s.status.clone());
            }
            continue;
        };
        match event {
            Event::StatusChanged { t, to, .. } => {
                word = Some(to.clone());
                // The first row already says the status at the start.
                if !out.last().is_some_and(|h: &Happening| h.t == *t && matches!(&h.what, What::Started { word } if word == to)) {
                    out.push(status_row(*t, to, samples));
                }
            }
            Event::NoticeRaised { t, kind: NoticeKind::Interrupted }
                if out.last().is_some_and(|h: &Happening| h.t == *t && matches!(&h.what, What::Status { word, .. } if word == "Interrupted")) =>
            {
                // The status row of the same second says it already.
            }
            Event::NoticeRaised { t, kind: NoticeKind::CacheRose } => {
                let to_cache = cache_at(samples, *t);
                let low = lowest_before(samples, *t);
                let what = match (low, to_cache) {
                    (Some((from, at)), Some(to)) => What::CacheRose { from, to, over_ms: t.0.saturating_sub(at.0) },
                    _ => What::Notice { notice: NoticeKind::CacheRose, level: Level::LookAtThis, cache: to_cache },
                };
                out.push(Happening { t: *t, mark: Some(Mark::LookAtThis), what });
            }
            Event::NoticeRaised { t, kind } => {
                let level = kind.level();
                out.push(Happening {
                    t: *t,
                    mark: Some(mark_of(level)),
                    what: What::Notice { notice: *kind, level, cache: cache_at(samples, *t) },
                });
            }
            Event::NoticeOver { .. } => {}
            Event::NotRead { t } => out.push(Happening { t: *t, mark: Some(Mark::NotYet), what: What::NotRead }),
            Event::ReadAgain { t } => {
                // The word of the first reading after it.
                let next = samples.iter().find(|s| s.t >= *t).map(|s| s.status.clone());
                let mark = next.as_deref().map(|w| state::of_status(&UnitStatus::from_word(w)).0);
                out.push(Happening { t: *t, mark, what: What::ReadAgain { word: next.or_else(|| word.clone()) } });
            }
            Event::Acknowledged { t, .. } => {
                // One row for one press, whatever number of notices it covered.
                if !out.last().is_some_and(|h| h.t == *t && h.what == What::Acknowledged) {
                    out.push(Happening { t: *t, mark: None, what: What::Acknowledged });
                }
            }
        }
    }
    out
}

fn mark_of(level: Level) -> Mark {
    match level {
        Level::LookAtThis => Mark::LookAtThis,
        Level::RightNow => Mark::Stopped,
    }
}

fn status_row(t: WallTime, word: &str, samples: &[&Sample]) -> Happening {
    let cache = cache_at(samples, t);
    Happening {
        t,
        mark: Some(state::of_status(&UnitStatus::from_word(word)).0),
        what: What::Status { word: word.to_owned(), cache, then: trend_after(samples, t, cache) },
    }
}

/// The cache of the reading at `t`, or of the last one before it within the same second.
fn cache_at(samples: &[&Sample], t: WallTime) -> Option<u64> {
    samples.iter().rev().find(|s| s.t <= t && t.0 - s.t.0 < 1_000).and_then(|s| s.cache)
}

/// Where the cache went in the [`TREND_AFTER_MS`] after `t`, from the readings only. Nothing
/// when it stayed, when it was not read, or when the readings stop.
fn trend_after(samples: &[&Sample], t: WallTime, at: Option<u64>) -> Option<Trend> {
    let at = at?;
    let later = samples.iter().filter(|s| s.t > t && s.t.0 <= t.0 + TREND_AFTER_MS).collect::<Vec<_>>();
    // A gap within the window (3 seconds or more between readings) means it was not read.
    let mut before = t;
    for s in &later {
        if s.t.0.saturating_sub(before.0) >= state::STALE_AFTER.as_millis() as u64 {
            return None;
        }
        before = s.t;
    }
    let end = later.last()?.cache?;
    match end.cmp(&at) {
        std::cmp::Ordering::Greater => Some(Trend::Rising),
        std::cmp::Ordering::Less => Some(Trend::GoingDown),
        std::cmp::Ordering::Equal => None,
    }
}

/// The lowest cache in the [`ROSE_WINDOW_MS`] before `t`, and the latest time it was there.
fn lowest_before(samples: &[&Sample], t: WallTime) -> Option<(u64, WallTime)> {
    let mut low: Option<(u64, WallTime)> = None;
    for s in samples.iter().filter(|s| s.t <= t && t.0 - s.t.0 <= ROSE_WINDOW_MS) {
        if let Some(cache) = s.cache {
            if low.is_none_or(|(l, _)| cache <= l) {
                low = Some((cache, s.t));
            }
        }
    }
    low
}
