//! What the main window shows for one unit (issue #12; docs/design.ja.md chapters 7.1, 7.3
//! and 10.2). Every choice is made here; the window only writes the sentences and draws.
//!
//! - [`Road`]: the line from the unit through the cache to the destination, and its mark. While
//!   the unit is read, the worse of the unit's status (7.1) and the notices that are on (7.3)
//!   decides it. While it is not read, it is the dotted line and "not yet" (7.1): it is not known
//!   whether the stream stopped.
//! - [`Situation`]: what the top sentence is about, with the numbers it may say.
//! - [`Graph`]: the last [`GRAPH_SPAN`] of readings, cut wherever the unit was not read, with a
//!   mark where a notice was raised.

use crate::alert::Level;
use crate::record::WallTime;
use crate::state::{Line, Mark, STALE_AFTER};
use serde::Serialize;
use std::collections::VecDeque;
use std::time::Duration;

/// How far back the graph goes (docs/design.ja.md chapter 10.2: "直近10分").
pub const GRAPH_SPAN: Duration = Duration::from_secs(10 * 60);

/// The colour a part takes: none while all is well, amber or red where a person should look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Plain,
    Amber,
    Red,
}

impl Tone {
    pub fn of(line: Line) -> Tone {
        match line {
            Line::WhiteSolid | Line::Dotted => Tone::Plain,
            Line::AmberDashed => Tone::Amber,
            Line::RedDashed => Tone::Red,
        }
    }
}

/// The road of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Road {
    /// From the unit into the cache: something comes out of the unit.
    pub into_cache: Line,
    /// From the cache to the destination.
    pub out: Line,
    /// The mark at the destination.
    pub mark: Mark,
    /// The colour of the cache's fill and of its number.
    pub tone: Tone,
}

impl Road {
    /// Not read: nothing is known about what flows.
    pub const NOT_READ: Road = Road { into_cache: Line::Dotted, out: Line::Dotted, mark: Mark::NotYet, tone: Tone::Plain };

    /// The road while the unit is read. `status` is the mark and line of chapter 7.1 for the
    /// unit's status, `level` the highest notice that is on.
    pub fn read(status: (Mark, Line), something_flows: bool, level: Option<Level>) -> Road {
        let (mark, out) = match (level, status) {
            (Some(Level::RightNow), _) => (Mark::Stopped, Line::RedDashed),
            // "Look at this" does not hide a status that is already as bad or worse.
            (Some(Level::LookAtThis), (Mark::Normal | Mark::NotYet, _)) => (Mark::LookAtThis, Line::AmberDashed),
            (_, status) => status,
        };
        let into_cache = if something_flows { Line::WhiteSolid } else { Line::Dotted };
        Road { into_cache, out, mark, tone: Tone::of(out) }
    }
}

/// Why the last reading failed, for the sentence while the unit is not read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NotReadBecause {
    /// No reply within 3 seconds.
    NoReply,
    /// The connection could not be made, or broke.
    NoConnection,
    /// The unit answered with this HTTP status instead of 200.
    HttpStatus { code: u16 },
    /// A reply came, but not in the shape of the official document. `detail` is in English.
    ReplyNotReadable { detail: String },
}

/// What the top sentence is about. The window writes the sentence; every number in it is here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Situation {
    /// Never read since Liveperch started.
    NeverRead { because: Option<NotReadBecause> },
    /// Read before, not now. The numbers of that reading are not current and are not given.
    NotRead {
        last_read_at: WallTime,
        /// The unit's word in the last reading.
        last_status: String,
        for_ms: u64,
        /// "It was Streaming and then could not be read" is on (chapter 7.1): look at this.
        look: bool,
        because: Option<NotReadBecause>,
    },
    /// The unit reports Interrupted.
    Interrupted {
        /// When Liveperch saw the change. `None` when it did not see it (it was already so at the
        /// first reading, or the change fell in a time not read).
        since: Option<WallTime>,
        for_ms: Option<u64>,
        cache: Option<u64>,
        /// "If it keeps rising like this, it is full in ...": only while rising.
        full_in_ms: Option<u64>,
    },
    /// The unit reports Flushing. Blackmagic does not document what it means.
    Flushing {
        since: Option<WallTime>,
        /// The cache in the reading where Flushing was first seen.
        cache_then: Option<u64>,
        cache_now: Option<u64>,
        /// Both are known and it is lower now.
        going_down: bool,
    },
    /// The unit reports Connecting.
    Connecting { since: Option<WallTime> },
    /// The unit reports Idle.
    Idle,
    /// A word the official document does not list. It is shown as it is, never as normal.
    UnknownWord { word: String },
    /// Streaming, with a cache notice on.
    CacheNotice {
        level: Level,
        /// The lowest cache in the graph's latest unbroken run, and the latest time it was there.
        low: u64,
        low_at: WallTime,
        /// The highest after that.
        high: u64,
        now: u64,
        /// "If it keeps rising like this, it is full in ...": only while rising.
        full_in_ms: Option<u64>,
    },
    /// Streaming, and the unit does not return `cache` (chapter 7.2).
    CacheNotReturned,
    /// Streaming, no notice.
    Calm,
}

/// One reading in the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GraphPoint {
    pub t: WallTime,
    pub bitrate: u64,
    pub cache: Option<u64>,
    /// The road's colour at that moment.
    pub tone: Tone,
}

/// A mark on the graph: a notice was raised, or the unit began to report Flushing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GraphMark {
    pub t: WallTime,
    pub level: Level,
}

/// What the window draws as the graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Graph {
    pub from: WallTime,
    pub to: WallTime,
    /// Unbroken runs of readings, oldest first. Between two runs the unit was not read: the
    /// line is cut there, never joined.
    pub runs: Vec<Vec<GraphPoint>>,
    pub marks: Vec<GraphMark>,
}

/// The readings and marks of the last [`GRAPH_SPAN`].
#[derive(Debug, Clone, Default)]
pub struct GraphKeeper {
    points: VecDeque<GraphPoint>,
    /// A "not read" fell after this point: the next point starts a new run.
    cut_after: Vec<WallTime>,
    marks: VecDeque<GraphMark>,
}

impl GraphKeeper {
    pub fn add_point(&mut self, point: GraphPoint) {
        if self.points.back().is_some_and(|last| point.t < last.t) {
            // This PC's clock went back: the old points cannot be placed on the new time axis.
            *self = GraphKeeper::default();
        }
        self.points.push_back(point);
        self.drop_old(point.t);
    }

    /// Sets the tone of the newest point, once the notices of its second are known.
    pub fn set_newest_tone(&mut self, at: WallTime, tone: Tone) {
        if let Some(last) = self.points.back_mut().filter(|p| p.t == at) {
            last.tone = tone;
        }
    }

    /// The unit stopped being read: the line is cut after the newest point.
    pub fn cut(&mut self) {
        if let Some(last) = self.points.back() {
            self.cut_after.push(last.t);
        }
    }

    pub fn add_mark(&mut self, mark: GraphMark) {
        match self.marks.back_mut() {
            // Two marks in the same second: the higher one is enough.
            Some(last) if last.t == mark.t => last.level = last.level.max(mark.level),
            _ => self.marks.push_back(mark),
        }
    }

    fn drop_old(&mut self, now: WallTime) {
        let from = WallTime(now.0.saturating_sub(GRAPH_SPAN.as_millis() as u64));
        while self.points.front().is_some_and(|p| p.t < from) {
            self.points.pop_front();
        }
        while self.marks.front().is_some_and(|m| m.t < from) {
            self.marks.pop_front();
        }
        self.cut_after.retain(|t| *t >= from);
    }

    /// The graph ending at `now`.
    pub fn graph(&self, now: WallTime) -> Graph {
        let from = WallTime(now.0.saturating_sub(GRAPH_SPAN.as_millis() as u64));
        let mut runs: Vec<Vec<GraphPoint>> = Vec::new();
        let mut run: Vec<GraphPoint> = Vec::new();
        for point in self.points.iter().filter(|p| p.t >= from && p.t <= now) {
            if let Some(last) = run.last() {
                let apart = Duration::from_millis(point.t.0.saturating_sub(last.t.0));
                if apart >= STALE_AFTER || self.cut_after.contains(&last.t) {
                    runs.push(std::mem::take(&mut run));
                }
            }
            run.push(*point);
        }
        if !run.is_empty() {
            runs.push(run);
        }
        let marks = self.marks.iter().filter(|m| m.t >= from && m.t <= now).copied().collect();
        Graph { from, to: now, runs, marks }
    }

    /// The newest unbroken run (what the cache sentence may speak about).
    pub fn latest_run(&self, now: WallTime) -> Vec<GraphPoint> {
        self.graph(now).runs.pop().unwrap_or_default()
    }
}

/// The lowest cache of a run, the latest time it was there, and the highest after it.
pub fn low_and_high(run: &[GraphPoint]) -> Option<(u64, WallTime, u64)> {
    let mut low: Option<(u64, WallTime)> = None;
    for point in run {
        if let Some(cache) = point.cache {
            if low.is_none_or(|(l, _)| cache <= l) {
                low = Some((cache, point.t));
            }
        }
    }
    let (low, low_at) = low?;
    let high = run.iter().filter(|p| p.t >= low_at).filter_map(|p| p.cache).max().unwrap_or(low);
    Some((low, low_at, high))
}

/// The shape put on the tray mark (issue #14): the white mark alone, or with the shape of the
/// worst of the registered units' marks on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayShape {
    /// Every unit's mark is "normal".
    Plain,
    /// Some unit's mark is "not yet": not read, not streaming, or a word Liveperch does not
    /// know. Also when no unit is registered.
    NotYet,
    /// "Look at this" or "reconnecting" somewhere: both are amber in the window.
    LookAtThis,
    /// "Stopped" somewhere.
    Stopped,
}

impl TrayShape {
    /// The worst of the units' marks. With no units, nothing is read: "not yet".
    pub fn of(marks: impl IntoIterator<Item = Mark>) -> TrayShape {
        marks
            .into_iter()
            .map(|mark| match mark {
                Mark::Normal => TrayShape::Plain,
                Mark::NotYet => TrayShape::NotYet,
                Mark::LookAtThis | Mark::Reconnecting => TrayShape::LookAtThis,
                Mark::Stopped => TrayShape::Stopped,
            })
            .max()
            .unwrap_or(TrayShape::NotYet)
    }
}
