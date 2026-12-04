//! Watching one unit: the readings go in, and out come the lines for the record and what the
//! window shows. Every decision is made here; `liveperch-client` only fetches and writes files.
//!
//! - A reading (or "no reading") comes in once a second.
//! - The record gets a new file when a stream starts (`record::starts_a_stream`) and is closed
//!   when the unit is Idle again. A time not read is marked with "not read" and "read again".
//! - The window gets a [`Snapshot`]. Its numbers are only those of a current reading: once the
//!   unit is not read, they are gone, not kept as if they were current. What its road, top
//!   sentence and graph show is decided in `screen`, from here.

use crate::alert::{Change, Events, Findings, History, Kind, Level, OnEvent, Thresholds};
use crate::reading::{Livestream, Product, UnitStatus};
use crate::record::{self, Event, Header, Line, Sample, WallTime};
use crate::screen::{self, Graph, GraphKeeper, GraphMark, GraphPoint, NotReadBecause, Road, Situation, Tone};
use crate::state::{self, Current, Latest, STALE_AFTER};
use serde::Serialize;
use std::time::{Duration, Instant};

/// While a "right now" notice is on and not acknowledged, its sound plays again this often
/// (issue #14). A provisional value with no official basis: change it once real use shows a
/// better one.
pub const RIGHT_NOW_AGAIN_AFTER: Duration = Duration::from_secs(30);

/// When Liveperch saw the unit's status change to the one it reports now.
#[derive(Debug, Clone, Copy)]
struct Since {
    at: Instant,
    wall: WallTime,
    cache: Option<u64>,
}

/// What to do with the record files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordAction {
    /// Start a new file with this header.
    Start(Header),
    /// Add a line to the open file.
    Add(Line),
    /// Close the open file.
    End,
}

/// One unit being watched.
#[derive(Debug)]
pub struct Monitor {
    name: String,
    address: String,
    thresholds: Thresholds,
    product: Option<Product>,
    latest: Latest,
    history: History,
    events: Events,
    last_status: Option<UnitStatus>,
    /// Whether the unit counted as read at the last tick.
    was_read: bool,
    /// A record file is open.
    streaming: bool,
    /// "Not read" was written and "read again" not yet.
    gap_open: bool,
    /// When the last reading arrived.
    last_reading: Option<(Instant, WallTime)>,
    /// When the current status began, if Liveperch saw it begin.
    since: Option<Since>,
    /// Why the latest attempt to read failed, until a reading arrives.
    because: Option<NotReadBecause>,
    graph: GraphKeeper,
    /// The graph's newest point waits for the notices of its second to get its colour.
    tone_pending: Option<WallTime>,
    /// The sound to play for the last tick, if any (issue #14).
    chime: Option<Level>,
    /// When the "right now" sound last played.
    last_right_now_chime: Option<Instant>,
}

impl Monitor {
    pub fn new(name: &str, address: &str, thresholds: Thresholds) -> Monitor {
        Monitor {
            name: name.to_owned(),
            address: address.to_owned(),
            thresholds,
            product: None,
            latest: Latest::default(),
            history: History::default(),
            events: Events::default(),
            last_status: None,
            was_read: false,
            streaming: false,
            gap_open: false,
            last_reading: None,
            since: None,
            because: None,
            graph: GraphKeeper::default(),
            tone_pending: None,
            chime: None,
            last_right_now_chime: None,
        }
    }

    /// The person renamed the unit. A record started from now on carries the new name; one
    /// already started keeps the name it started with.
    pub fn rename(&mut self, name: &str) {
        self.name = name.to_owned();
    }

    /// The reply to `GET /system/product`.
    pub fn product(&mut self, product: Product) {
        self.product = Some(product);
    }

    /// A reading of `/livestreams/0` that arrived at `at` (`wall` on this PC's clock).
    pub fn reading(&mut self, at: Instant, wall: WallTime, reading: Livestream) -> Vec<RecordAction> {
        let mut actions = Vec::new();
        if !self.streaming && record::starts_a_stream(self.last_status.as_ref(), &reading.status) {
            self.streaming = true;
            self.gap_open = false;
            actions.push(RecordAction::Start(Header {
                format: record::FORMAT,
                started_at: wall,
                unit_name: self.name.clone(),
                unit_address: self.address.clone(),
                product_name: self.product.as_ref().and_then(|p| p.product_name.clone()),
                software_version: self.product.as_ref().and_then(|p| p.software_version.clone()),
            }));
        }
        if self.streaming {
            if self.gap_open {
                self.gap_open = false;
                actions.push(RecordAction::Add(Line::Event(Event::ReadAgain { t: wall })));
            }
            if let Some(before) = self.last_status.as_ref().filter(|s| **s != reading.status) {
                let (from, to) = (before.word().to_owned(), reading.status.word().to_owned());
                actions.push(RecordAction::Add(Line::Event(Event::StatusChanged { t: wall, from, to })));
            }
            actions.push(RecordAction::Add(Line::Sample(Sample::new(wall, &reading))));
        }
        self.history.record(at, &reading, &self.thresholds);
        // "Since" is said only for a change Liveperch saw between two readings with no time
        // not read between them.
        let unbroken = self.last_reading.is_some_and(|(last, _)| at.saturating_duration_since(last) < STALE_AFTER);
        if !unbroken {
            self.since = None;
        } else if self.last_status.as_ref() != Some(&reading.status) {
            self.since = Some(Since { at, wall, cache: reading.cache });
            if reading.status == UnitStatus::Flushing {
                // Flushing is "look at this" (chapter 7.1) without being a cache notice.
                self.graph.add_mark(GraphMark { t: wall, level: Level::LookAtThis });
            }
        }
        self.graph.add_point(GraphPoint { t: wall, bitrate: reading.bitrate, cache: reading.cache, tone: Tone::Plain });
        self.last_reading = Some((at, wall));
        self.tone_pending = Some(wall);
        self.because = None;
        self.last_status = Some(reading.status.clone());
        if self.streaming && record::ends_a_stream(&reading.status) {
            self.streaming = false;
            actions.push(RecordAction::End);
        }
        self.latest.record(at, reading);
        actions
    }

    /// Once a second, after the reading (or the lack of one): decides "not read" and the
    /// notices, and returns the record lines for them.
    pub fn tick(&mut self, now: Instant, wall: WallTime) -> Vec<RecordAction> {
        let mut actions = Vec::new();
        let read = matches!(self.latest.current(now), Current::Read(_));
        if self.was_read && !read {
            self.graph.cut();
            if self.streaming {
                self.gap_open = true;
                actions.push(RecordAction::Add(Line::Event(Event::NotRead { t: wall })));
            }
        }
        self.was_read = read;

        let found = self.history.findings(now, &self.thresholds);
        let mut raised: Option<Level> = None;
        for change in self.events.update(now, &found, &self.thresholds) {
            let line = match change {
                Change::Raised(kind) => {
                    raised = raised.max(Some(kind.level()));
                    self.graph.add_mark(GraphMark { t: wall, level: kind.level() });
                    Event::NoticeRaised { t: wall, kind: kind.into() }
                }
                Change::Recovered(kind) => Event::NoticeOver { t: wall, kind: kind.into() },
            };
            if self.streaming {
                actions.push(RecordAction::Add(Line::Event(line)));
            }
        }
        if let Some(point) = self.tone_pending.take() {
            self.graph.set_newest_tone(point, self.road(now).tone);
        }
        self.chime = self.chime_now(now, raised);
        actions
    }

    /// The sound for this tick: the level of a notice just raised, or "right now" again while
    /// one is on, not acknowledged, and [`RIGHT_NOW_AGAIN_AFTER`] has passed since it last played.
    /// "Look at this" plays once, when it is raised.
    fn chime_now(&mut self, now: Instant, raised: Option<Level>) -> Option<Level> {
        let right_now_waiting = self.events.on().iter().any(|e| !e.acknowledged && e.kind.level() == Level::RightNow);
        let again = right_now_waiting
            && self.last_right_now_chime.is_none_or(|last| now.saturating_duration_since(last) >= RIGHT_NOW_AGAIN_AFTER);
        let chime = if again { Some(Level::RightNow) } else { raised };
        if chime == Some(Level::RightNow) {
            self.last_right_now_chime = Some(now);
        }
        chime
    }

    /// The sound to play for the last tick, if any. Whether it plays is the person's setting.
    pub fn chime(&self) -> Option<Level> {
        self.chime
    }

    /// The latest attempt to read failed, for this reason.
    pub fn failed(&mut self, because: NotReadBecause) {
        self.because = Some(because);
    }

    fn road(&self, now: Instant) -> Road {
        match self.latest.current(now) {
            Current::NotRead { .. } => Road::NOT_READ,
            current @ Current::Read(reading) => {
                let shown = state::shown(current);
                let flows = !matches!(reading.status, UnitStatus::Idle | UnitStatus::Unknown(_));
                Road::read((shown.mark, shown.line), flows, self.events.level())
            }
        }
    }

    fn situation(&self, now: Instant, wall: WallTime, found: &Findings) -> Situation {
        let reading = match self.latest.current(now) {
            Current::Read(reading) => reading,
            Current::NotRead { last_read_at: None, .. } => return Situation::NeverRead { because: self.because.clone() },
            Current::NotRead { last_read_at: Some(at), last_status } => {
                return Situation::NotRead {
                    last_read_at: self.last_reading.map_or(wall, |(_, w)| w),
                    last_status: last_status.map(|s| s.word().to_owned()).unwrap_or_default(),
                    for_ms: now.saturating_duration_since(at).as_millis() as u64,
                    look: self.events.on().iter().any(|e| e.kind == Kind::NotReadWhileStreaming),
                    because: self.because.clone(),
                };
            }
        };
        let full_in_ms = found.full_in_if_it_keeps_rising.map(|d| d.as_millis() as u64);
        let since = self.since.map(|s| s.wall);
        match &reading.status {
            UnitStatus::Interrupted => Situation::Interrupted {
                since,
                for_ms: self.since.map(|s| now.saturating_duration_since(s.at).as_millis() as u64),
                cache: reading.cache,
                full_in_ms,
            },
            UnitStatus::Flushing => {
                let cache_then = self.since.and_then(|s| s.cache);
                let going_down = matches!((cache_then, reading.cache), (Some(then), Some(now)) if now < then);
                Situation::Flushing { since, cache_then, cache_now: reading.cache, going_down }
            }
            UnitStatus::Connecting => Situation::Connecting { since },
            UnitStatus::Idle => Situation::Idle,
            UnitStatus::Unknown(word) => Situation::UnknownWord { word: word.clone() },
            UnitStatus::Streaming => {
                let cache_notice = self
                    .events
                    .on()
                    .iter()
                    .filter(|e| e.kind != Kind::NotReadWhileStreaming && e.kind != Kind::Interrupted)
                    .map(|e| e.kind.level())
                    .max();
                let low_high = screen::low_and_high(&self.graph.latest_run(wall));
                match (cache_notice, reading.cache, low_high) {
                    (Some(level), Some(now_cache), Some((low, low_at, high))) => {
                        Situation::CacheNotice { level, low, low_at, high, now: now_cache, full_in_ms }
                    }
                    _ if reading.cache.is_none() => Situation::CacheNotReturned,
                    _ => Situation::Calm,
                }
            }
        }
    }

    /// Whether the unit counted as read at the last tick.
    pub fn is_read(&self) -> bool {
        self.was_read
    }

    /// The person pressed "acknowledged".
    pub fn acknowledge(&mut self, kind: Kind, wall: WallTime) -> Vec<RecordAction> {
        self.events.acknowledge(kind);
        if self.streaming {
            vec![RecordAction::Add(Line::Event(Event::Acknowledged { t: wall, kind: kind.into() }))]
        } else {
            Vec::new()
        }
    }

    /// "I have seen this": every notice that is on and not yet acknowledged.
    pub fn acknowledge_all(&mut self, wall: WallTime) -> Vec<RecordAction> {
        let kinds: Vec<Kind> = self.events.on().iter().filter(|e| !e.acknowledged).map(|e| e.kind).collect();
        kinds.into_iter().flat_map(|kind| self.acknowledge(kind, wall)).collect()
    }

    /// What the window shows at `now` (`wall` on this PC's clock).
    pub fn snapshot(&self, now: Instant, wall: WallTime) -> Snapshot {
        let current = self.latest.current(now);
        let found: Findings = self.history.findings(now, &self.thresholds);
        let read_idle = matches!(current, Current::Read(r) if r.status == UnitStatus::Idle);
        let (status, numbers) = match current {
            Current::Read(r) => (
                Some(r.status.word().to_owned()),
                Some(Numbers { bitrate: r.bitrate, cache: r.cache, duration: r.duration }),
            ),
            Current::NotRead { .. } => (None, None),
        };
        let since_last_ms = self.last_reading.map(|(at, _)| now.saturating_duration_since(at).as_millis() as u64);
        Snapshot {
            name: self.name.clone(),
            address: self.address.clone(),
            product_name: self.product.as_ref().and_then(|p| p.product_name.clone()),
            software_version: self.product.as_ref().and_then(|p| p.software_version.clone()),
            status,
            read_idle,
            road: self.road(now),
            situation: self.situation(now, wall, &found),
            since_last_reading_ms: since_last_ms,
            numbers,
            level: self.events.level(),
            notices: self.events.on(),
            unacknowledged: self.events.on().iter().any(|e| !e.acknowledged),
            full_in_ms_if_it_keeps_rising: found.full_in_if_it_keeps_rising.map(|d| d.as_millis() as u64),
            cache_not_returned: found.cache_not_returned,
            graph: self.graph.graph(wall),
        }
    }
}

/// The numbers of a current reading, as the unit returned them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Numbers {
    pub bitrate: u64,
    pub cache: Option<u64>,
    pub duration: Option<u64>,
}

/// What the window gets for one unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    pub name: String,
    pub address: String,
    pub product_name: Option<String>,
    pub software_version: Option<String>,
    /// The unit's word, when read. `None` when not read.
    pub status: Option<String>,
    /// Read now, and the unit says Idle. Liveperch's notices about itself wait until every unit
    /// is like this (docs/design.ja.md 14.3, 14.9): a unit not read is not taken as not streaming.
    pub read_idle: bool,
    pub road: Road,
    pub situation: Situation,
    /// How long since the last reading arrived, if one ever did.
    pub since_last_reading_ms: Option<u64>,
    /// Only when read now.
    pub numbers: Option<Numbers>,
    pub level: Option<Level>,
    pub notices: Vec<OnEvent>,
    /// A notice is on that nobody has acknowledged: "I have seen this" is shown.
    pub unacknowledged: bool,
    pub full_in_ms_if_it_keeps_rising: Option<u64>,
    pub cache_not_returned: bool,
    pub graph: Graph,
}
