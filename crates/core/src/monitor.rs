//! Watching one unit: the readings go in, and out come the lines for the record and what the
//! window shows. Every decision is made here; `liveperch-client` only fetches and writes files.
//!
//! - A reading (or "no reading") comes in once a second.
//! - The record gets a new file when a stream starts (`record::starts_a_stream`) and is closed
//!   when the unit is Idle again. A time not read is marked with "not read" and "read again".
//! - The window gets a [`Snapshot`]. Its numbers are only those of a current reading: once the
//!   unit is not read, they are gone, not kept as if they were current.

use crate::alert::{Change, Events, Findings, History, Kind, Level, OnEvent, Thresholds};
use crate::reading::{Livestream, Product, UnitStatus};
use crate::record::{self, Event, Header, Line, Sample, WallTime};
use crate::state::{self, Current, Latest, What};
use serde::Serialize;
use std::time::Instant;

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
        }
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
        if self.was_read && !read && self.streaming {
            self.gap_open = true;
            actions.push(RecordAction::Add(Line::Event(Event::NotRead { t: wall })));
        }
        self.was_read = read;

        let found = self.history.findings(now, &self.thresholds);
        for change in self.events.update(now, &found, &self.thresholds) {
            let line = match change {
                Change::Raised(kind) => Event::NoticeRaised { t: wall, kind: kind.into() },
                Change::Recovered(kind) => Event::NoticeOver { t: wall, kind: kind.into() },
            };
            if self.streaming {
                actions.push(RecordAction::Add(Line::Event(line)));
            }
        }
        actions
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

    /// What the window shows at `now`.
    pub fn snapshot(&self, now: Instant) -> Snapshot {
        let current = self.latest.current(now);
        let shown = state::shown(current);
        let found: Findings = self.history.findings(now, &self.thresholds);
        let (status, not_read_for_ms) = match shown.what {
            What::Status(status) => (Some(status.word().to_owned()), None),
            What::NotRead { last_read_at } => {
                (None, last_read_at.map(|at| now.saturating_duration_since(at).as_millis() as u64))
            }
        };
        let numbers = match current {
            Current::Read(r) => Some(Numbers { bitrate: r.bitrate, cache: r.cache, duration: r.duration }),
            Current::NotRead { .. } => None,
        };
        Snapshot {
            name: self.name.clone(),
            address: self.address.clone(),
            product_name: self.product.as_ref().and_then(|p| p.product_name.clone()),
            software_version: self.product.as_ref().and_then(|p| p.software_version.clone()),
            status,
            mark: shown.mark,
            line: shown.line,
            not_read_for_ms,
            numbers,
            level: self.events.level(),
            notices: self.events.on(),
            full_in_ms_if_it_keeps_rising: found.full_in_if_it_keeps_rising.map(|d| d.as_millis() as u64),
            cache_not_returned: found.cache_not_returned,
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
    pub mark: state::Mark,
    pub line: state::Line,
    /// How long since the last reading, when not read and there was one.
    pub not_read_for_ms: Option<u64>,
    /// Only when read now.
    pub numbers: Option<Numbers>,
    pub level: Option<Level>,
    pub notices: Vec<OnEvent>,
    pub full_in_ms_if_it_keeps_rising: Option<u64>,
    pub cache_not_returned: bool,
}
