//! When to say "look at this" (見てほしい) and "right now" (いますぐ): docs/design.ja.md
//! chapters 7.2 and 7.3.
//!
//! - Every number is a [`Thresholds`] setting. The defaults are the table's values, which have
//!   no official basis: they are provisional until a real unit is measured (M0, issue #4).
//! - Only numbers that were read are used. Readings on the two sides of a time when the unit was
//!   not read are never joined: a rise or a rate is computed only inside the latest unbroken run
//!   of readings.
//! - No cache notice while the unit is Idle, or when it does not return `cache`.
//! - "It was Streaming and then could not be read" is "look at this", never "right now".
//! - "Acknowledged" stops a notice from being raised again for the same event. The event stays
//!   until it has been clear for [`Thresholds::recover_after`], so its mark stays until then.
//!
//! This module only decides. Sounds and the tray mark are elsewhere.

use crate::reading::{Livestream, UnitStatus};
use crate::state::STALE_AFTER;
use serde::Serialize;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The numbers of chapter 7.2. All of them are settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thresholds {
    /// "Look at this": the cache rose by this many points ...
    pub rise_points: u64,
    /// ... from its lowest value in this window.
    pub rise_window: Duration,
    /// "Look at this": the cache stayed at or above this percent ...
    pub sustained_level: u64,
    /// ... for this long.
    pub sustained_for: Duration,
    /// "Right now": the cache is at or above this percent.
    pub now_level: u64,
    /// "Right now": at the rise of this last window ...
    pub rate_window: Duration,
    /// ... the cache would reach 100 % within this.
    pub full_within: Duration,
    /// An event is over when its condition has been clear, with the unit read, for this long.
    pub recover_after: Duration,
}

impl Default for Thresholds {
    /// The table of chapter 7.2. **Provisional values** without an official basis; measured and
    /// replaced in M0 (issue #4).
    fn default() -> Thresholds {
        Thresholds {
            rise_points: 10,
            rise_window: Duration::from_secs(30),
            sustained_level: 25,
            sustained_for: Duration::from_secs(10),
            now_level: 80,
            rate_window: Duration::from_secs(10),
            full_within: Duration::from_secs(60),
            recover_after: Duration::from_secs(30),
        }
    }
}

/// How urgent a notice is. There are two only (docs/design.ja.md chapter 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// 見てほしい
    LookAtThis,
    /// いますぐ
    RightNow,
}

/// The conditions of chapter 7.2 (and "not read while streaming" of 7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The cache rose by [`Thresholds::rise_points`] from its lowest in the window.
    CacheRose,
    /// The cache stayed at or above [`Thresholds::sustained_level`].
    CacheStayedHigh,
    /// The unit's status is Interrupted.
    Interrupted,
    /// The cache is at or above [`Thresholds::now_level`].
    CacheVeryHigh,
    /// At the recent rise, the cache would reach 100 % within [`Thresholds::full_within`].
    CacheFillingFast,
    /// The unit was Streaming, and then could not be read.
    NotReadWhileStreaming,
}

impl Kind {
    pub fn level(self) -> Level {
        match self {
            Kind::CacheRose | Kind::CacheStayedHigh | Kind::NotReadWhileStreaming => Level::LookAtThis,
            Kind::Interrupted | Kind::CacheVeryHigh | Kind::CacheFillingFast => Level::RightNow,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sample {
    at: Instant,
    streaming_state: Watched,
    cache: Option<u64>,
}

/// The part of the status the rules look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Watched {
    Idle,
    Streaming,
    Interrupted,
    /// Connecting, Flushing, or a word Liveperch does not know.
    Other,
}

impl From<&UnitStatus> for Watched {
    fn from(status: &UnitStatus) -> Watched {
        match status {
            UnitStatus::Idle => Watched::Idle,
            UnitStatus::Streaming => Watched::Streaming,
            UnitStatus::Interrupted => Watched::Interrupted,
            _ => Watched::Other,
        }
    }
}

/// The recent readings of one unit, as the rules need them.
#[derive(Debug, Clone, Default)]
pub struct History {
    samples: VecDeque<Sample>,
}

/// What the rules found at one moment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Findings {
    /// The conditions that hold now.
    pub holding: Vec<Kind>,
    /// "If the cache keeps rising like this, it is full in ..." Only when it is rising, computed
    /// from two numbers that were read. Always shown with "if it keeps rising like this": it is
    /// not a forecast.
    pub full_in_if_it_keeps_rising: Option<Duration>,
    /// The unit is read and not Idle, but does not return `cache`, so there are no cache notices.
    pub cache_not_returned: bool,
    /// The unit is not read now, so the cache rules could not be checked.
    pub not_read: bool,
}

impl History {
    /// Adds a reading that arrived at `at`. A reading older than the newest one kept is dropped.
    pub fn record(&mut self, at: Instant, reading: &Livestream, thresholds: &Thresholds) {
        if self.samples.back().is_some_and(|last| last.at > at) {
            return;
        }
        self.samples.push_back(Sample { at, streaming_state: (&reading.status).into(), cache: reading.cache });
        // Keep what the longest rule can look back at, and a little more.
        let keep = thresholds.rise_window.max(thresholds.sustained_for).max(thresholds.rate_window) + STALE_AFTER;
        while self.samples.front().is_some_and(|first| at.saturating_duration_since(first.at) > keep) {
            self.samples.pop_front();
        }
    }

    /// The latest unbroken run of readings: no two neighbours are [`STALE_AFTER`] or more apart,
    /// so the unit was read all through it.
    fn unbroken_run(&self) -> impl DoubleEndedIterator<Item = &Sample> {
        let mut start = 0;
        for i in 1..self.samples.len() {
            if self.samples[i].at.saturating_duration_since(self.samples[i - 1].at) >= STALE_AFTER {
                start = i;
            }
        }
        self.samples.range(start..)
    }

    /// Applies the rules at `now`.
    pub fn findings(&self, now: Instant, t: &Thresholds) -> Findings {
        let Some(last) = self.samples.back() else {
            return Findings { not_read: true, ..Findings::default() };
        };
        if now.saturating_duration_since(last.at) >= STALE_AFTER {
            let mut holding = Vec::new();
            if last.streaming_state == Watched::Streaming {
                holding.push(Kind::NotReadWhileStreaming);
            }
            return Findings { holding, not_read: true, ..Findings::default() };
        }

        let mut found = Findings::default();
        if last.streaming_state == Watched::Interrupted {
            found.holding.push(Kind::Interrupted);
        }
        if last.streaming_state == Watched::Idle {
            return found;
        }
        let Some(cache) = last.cache else {
            found.cache_not_returned = true;
            return found;
        };

        // The readings inside one window, newest first, with their cache.
        let run: Vec<(Instant, u64)> =
            self.unbroken_run().rev().map_while(|s| s.cache.map(|c| (s.at, c))).collect();
        let within = |window: Duration| run.iter().take_while(move |(at, _)| last.at.saturating_duration_since(*at) <= window);

        if cache >= t.now_level {
            found.holding.push(Kind::CacheVeryHigh);
        }

        let lowest = within(t.rise_window).map(|(_, c)| *c).min().unwrap_or(cache);
        if cache.saturating_sub(lowest) >= t.rise_points {
            found.holding.push(Kind::CacheRose);
        }

        let high_since = run.iter().take_while(|(_, c)| *c >= t.sustained_level).last().map(|(at, _)| *at);
        if high_since.is_some_and(|since| last.at.saturating_duration_since(since) >= t.sustained_for) {
            found.holding.push(Kind::CacheStayedHigh);
        }

        // The rise over the last rate_window: from the newest reading at least that old.
        if let Some((then, then_cache)) = run.iter().find(|(at, _)| last.at.saturating_duration_since(*at) >= t.rate_window) {
            let span = last.at.saturating_duration_since(*then).as_secs_f64();
            if cache > *then_cache && span > 0.0 {
                let per_second = (cache - then_cache) as f64 / span;
                let full_in = Duration::from_secs_f64(100u64.saturating_sub(cache) as f64 / per_second);
                found.full_in_if_it_keeps_rising = Some(full_in);
                if full_in <= t.full_within {
                    found.holding.push(Kind::CacheFillingFast);
                }
            }
        }
        found
    }
}

/// A change to tell the person about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// A new event: notify (unless notices are turned off).
    Raised(Kind),
    /// The event is over: its condition has been clear for [`Thresholds::recover_after`].
    Recovered(Kind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Event {
    kind: Kind,
    acknowledged: bool,
    /// Since when the condition has been clear while the unit was read.
    clear_since: Option<Instant>,
}

/// The events of one unit: raised once, acknowledged, and over when clear for long enough.
#[derive(Debug, Clone, Default)]
pub struct Events {
    events: Vec<Event>,
}

/// An event that is on, for the mark and the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OnEvent {
    pub kind: Kind,
    pub acknowledged: bool,
}

impl Events {
    /// Takes the findings at `now` and returns what changed.
    ///
    /// While the unit is not read, the cache conditions cannot be checked, so the time towards
    /// "over" does not run for them.
    pub fn update(&mut self, now: Instant, found: &Findings, t: &Thresholds) -> Vec<Change> {
        let mut changes = Vec::new();
        for event in &mut self.events {
            let holding = found.holding.contains(&event.kind);
            // Not read: whether a cache or status condition still holds is not known.
            let unknown = found.not_read && event.kind != Kind::NotReadWhileStreaming;
            if holding || unknown {
                event.clear_since = None;
            } else if event.clear_since.is_none() {
                event.clear_since = Some(now);
            }
        }
        self.events.retain(|event| {
            let over = event.clear_since.is_some_and(|since| now.saturating_duration_since(since) >= t.recover_after);
            if over {
                changes.push(Change::Recovered(event.kind));
            }
            !over
        });
        for kind in &found.holding {
            if !self.events.iter().any(|e| e.kind == *kind) {
                self.events.push(Event { kind: *kind, acknowledged: false, clear_since: None });
                changes.push(Change::Raised(*kind));
            }
        }
        changes
    }

    /// "Acknowledged": the event is not raised again until it is over. Its mark stays.
    pub fn acknowledge(&mut self, kind: Kind) {
        for event in &mut self.events {
            if event.kind == kind {
                event.acknowledged = true;
            }
        }
    }

    /// The events that are on, in the order they were raised.
    pub fn on(&self) -> Vec<OnEvent> {
        self.events.iter().map(|e| OnEvent { kind: e.kind, acknowledged: e.acknowledged }).collect()
    }

    /// The highest level that is on, if any.
    pub fn level(&self) -> Option<Level> {
        self.events.iter().map(|e| e.kind.level()).max()
    }
}
