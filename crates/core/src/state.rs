//! What Liveperch shows for a unit: the unit's status, or "not read".
//!
//! docs/design.ja.md chapters 6.2 and 7.1:
//! - A reading counts as current for 3 seconds after it arrived. After that the unit is "not
//!   read", and the last numbers are not shown as current any more.
//! - The unit's words are shown as they are. A word Liveperch does not know is never shown as
//!   normal.
//! - "Not read" is never red: it is not known whether the stream stopped or only Liveperch cannot
//!   see the unit. (The notice for "it was streaming and then could not be read" is decided in
//!   `alert`, issue #8.)
//!
//! The clock is not read here. Every function takes `now`, so tests can set the time.

use crate::reading::{Livestream, UnitStatus};
use serde::Serialize;
use std::time::{Duration, Instant};

/// How long a reading counts as current (docs/design.ja.md chapter 6.2).
pub const STALE_AFTER: Duration = Duration::from_secs(3);

/// The latest reading of `/livestreams/0` from one unit, from a `GET` or from a WebSocket notice.
#[derive(Debug, Clone, Default)]
pub struct Latest {
    last: Option<(Instant, Livestream)>,
}

/// The reading to show at a given moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Current<'a> {
    /// Read less than [`STALE_AFTER`] ago.
    Read(&'a Livestream),
    /// Nothing read in the last [`STALE_AFTER`].
    NotRead {
        /// When the last reading arrived, if there ever was one. Only for saying "last read at";
        /// its numbers are not current.
        last_read_at: Option<Instant>,
        /// The status in that last reading, so a later rule can tell "was streaming".
        last_status: Option<&'a UnitStatus>,
    },
}

impl Latest {
    /// Keeps a reading that arrived at `at`. A reading older than the one kept (a slow reply
    /// that arrives after a newer notice) is not kept.
    pub fn record(&mut self, at: Instant, reading: Livestream) {
        if self.last.as_ref().is_some_and(|(kept_at, _)| *kept_at > at) {
            return;
        }
        self.last = Some((at, reading));
    }

    pub fn current(&self, now: Instant) -> Current<'_> {
        match &self.last {
            Some((at, reading)) if now.saturating_duration_since(*at) < STALE_AFTER => Current::Read(reading),
            Some((at, reading)) => Current::NotRead { last_read_at: Some(*at), last_status: Some(&reading.status) },
            None => Current::NotRead { last_read_at: None, last_status: None },
        }
    }
}

/// The mark beside a unit (docs/design.ja.md chapter 7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    /// まだ
    NotYet,
    /// つなぎ直し中
    Reconnecting,
    /// 正常
    Normal,
    /// 見てほしい
    LookAtThis,
    /// 止まった
    Stopped,
}

/// How the unit's line is drawn (docs/design.ja.md chapter 7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Line {
    Dotted,
    AmberDashed,
    WhiteSolid,
    RedDashed,
}

/// What is shown for a unit. The sentence itself is written by the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown<'a> {
    pub mark: Mark,
    pub line: Line,
    pub what: What<'a>,
}

/// What the sentence is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What<'a> {
    /// The unit's status, with its word as the unit wrote it.
    Status(&'a UnitStatus),
    /// Not read, with when it was last read.
    NotRead { last_read_at: Option<Instant> },
}

/// The table in docs/design.ja.md chapter 7.1.
pub fn shown(current: Current<'_>) -> Shown<'_> {
    let status = match current {
        Current::Read(reading) => &reading.status,
        Current::NotRead { last_read_at, .. } => {
            return Shown { mark: Mark::NotYet, line: Line::Dotted, what: What::NotRead { last_read_at } };
        }
    };
    let (mark, line) = of_status(status);
    Shown { mark, line, what: What::Status(status) }
}

/// The mark and line of a status read from the unit (chapter 7.1). Also used for the record.
pub fn of_status(status: &UnitStatus) -> (Mark, Line) {
    match status {
        UnitStatus::Idle => (Mark::NotYet, Line::Dotted),
        UnitStatus::Connecting => (Mark::Reconnecting, Line::AmberDashed),
        UnitStatus::Streaming => (Mark::Normal, Line::WhiteSolid),
        UnitStatus::Flushing => (Mark::LookAtThis, Line::AmberDashed),
        UnitStatus::Interrupted => (Mark::Stopped, Line::RedDashed),
        UnitStatus::Unknown(_) => (Mark::NotYet, Line::Dotted),
    }
}
