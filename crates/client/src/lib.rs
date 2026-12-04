//! Talks to the registered units: `GET` to the URLs the core makes, and nothing else.
//!
//! - Only [`ReadUrl`]s are fetched, and only the core can make one, so only the places the core
//!   allows are ever asked. There is no way here to send anything but `GET`.
//! - No proxy, no redirects, no TLS, no name lookup (the URLs hold IP addresses): a request goes
//!   straight to the unit on the LAN and nowhere else.
//! - A reply has [`STALE_AFTER`] (3 seconds) to arrive.
//! - Every decision about what was read is made by the core's [`Monitor`]. This crate fetches,
//!   hands the replies over, and writes the record files the monitor asks for.
//! - The WebSocket is added after M0, once its URL is known (issue #2).

use liveperch_core::monitor::{Monitor, RecordAction, Snapshot};
use liveperch_core::reading;
use liveperch_core::record::{Line, WallTime, Writer};
use liveperch_core::screen::NotReadBecause;
use liveperch_core::state::STALE_AFTER;
use liveperch_core::unit::{ReadUrl, UnitUrls};
use serde::Serialize;
use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

/// How often a unit is read (docs/design.ja.md chapter 6.2).
pub const READ_EVERY: Duration = Duration::from_secs(1);

/// Why a `GET` did not give a reply body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// No reply within 3 seconds.
    NoReply,
    /// The connection could not be made, or broke.
    Connection(String),
    /// The unit answered with this HTTP status instead of 200.
    Status(u16),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FetchError::NoReply => write!(f, "no reply within {} seconds", STALE_AFTER.as_secs()),
            FetchError::Connection(e) => write!(f, "the connection failed: {e}"),
            FetchError::Status(code) => write!(f, "the unit answered with HTTP {code}"),
        }
    }
}

impl std::error::Error for FetchError {}

impl From<&FetchError> for NotReadBecause {
    fn from(e: &FetchError) -> NotReadBecause {
        match e {
            FetchError::NoReply => NotReadBecause::NoReply,
            FetchError::Connection(_) => NotReadBecause::NoConnection,
            FetchError::Status(code) => NotReadBecause::HttpStatus { code: *code },
        }
    }
}

/// The HTTP client, set up to read only.
#[derive(Debug, Clone)]
pub struct Http {
    client: reqwest::Client,
}

impl Http {
    pub fn new() -> Result<Http, reqwest::Error> {
        let client = reqwest::Client::builder()
            // Straight to the unit: never through a proxy set in the system or the environment.
            .no_proxy()
            // A unit cannot send Liveperch to another place, such as the stream settings.
            .redirect(reqwest::redirect::Policy::none())
            .timeout(STALE_AFTER)
            .build()?;
        Ok(Http { client })
    }

    /// `GET`, and nothing else, to a URL the core made.
    pub async fn get(&self, url: &ReadUrl) -> Result<String, FetchError> {
        let reply = self.client.get(url.as_str()).send().await.map_err(fetch_error)?;
        if reply.status() != reqwest::StatusCode::OK {
            return Err(FetchError::Status(reply.status().as_u16()));
        }
        reply.text().await.map_err(fetch_error)
    }
}

fn fetch_error(e: reqwest::Error) -> FetchError {
    if e.is_timeout() {
        FetchError::NoReply
    } else {
        FetchError::Connection(e.to_string())
    }
}

/// What the window gets once a second for one unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Update {
    pub snapshot: Snapshot,
    /// Why the last reading failed, if it did: the fetch or the reply's shape.
    pub reading_problem: Option<String>,
    /// Why the record could not be written, if it could not. Recording stops until the next
    /// stream; the window must say so.
    pub record_problem: Option<String>,
}

/// Reads one unit every second, for as long as the future runs. Drop it to stop.
///
/// `/system/product` is read once at the start and once each time the unit is read again after
/// a time not read. Record files go in `records`.
pub async fn watch(http: Http, urls: UnitUrls, mut monitor: Monitor, records: PathBuf, mut on_update: impl FnMut(Update)) {
    let mut ticks = tokio::time::interval(READ_EVERY);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut writer: Option<Writer> = None;
    let mut record_problem: Option<String> = None;
    let mut product_wanted = true;
    let mut ever_read = false;

    loop {
        ticks.tick().await;
        if product_wanted {
            // Asked once per connection, whatever the answer: the document says a unit may answer
            // 501 here. Without an answer the product stays unknown, and the window says so.
            product_wanted = false;
            if let Ok(text) = http.get(&urls.product).await {
                if let Ok(product) = reading::product(&text) {
                    monitor.product(product);
                }
            }
        }

        let result = http.get(&urls.livestream).await;
        let (at, wall) = (Instant::now(), WallTime::from_system(SystemTime::now()));
        let mut actions = Vec::new();
        let reading_problem = match result {
            Err(e) => {
                monitor.failed((&e).into());
                Some(e.to_string())
            }
            Ok(text) => match reading::livestream(&text) {
                Ok(live) => {
                    actions.extend(monitor.reading(at, wall, live));
                    None
                }
                Err(e) => {
                    monitor.failed(NotReadBecause::ReplyNotReadable { detail: e.to_string() });
                    Some(e.to_string())
                }
            },
        };
        let was_read = monitor.is_read();
        actions.extend(monitor.tick(at, wall));
        if !was_read && monitor.is_read() && ever_read {
            // Read again after a time not read: the unit may have been restarted or updated.
            product_wanted = true;
        }
        ever_read |= monitor.is_read();

        for action in actions {
            let starting = matches!(action, RecordAction::Start(_));
            match apply(action, &mut writer, &records) {
                // A new file was made: recording works again.
                Ok(()) if starting => record_problem = None,
                Ok(()) => {}
                Err(e) => {
                    record_problem = Some(e.to_string());
                    writer = None;
                }
            }
        }
        on_update(Update { snapshot: monitor.snapshot(at, wall), reading_problem, record_problem: record_problem.clone() });
    }
}

fn apply(action: RecordAction, writer: &mut Option<Writer>, records: &std::path::Path) -> std::io::Result<()> {
    match action {
        RecordAction::Start(header) => {
            *writer = Some(Writer::create(records, &header)?);
        }
        RecordAction::Add(line) => {
            if let Some(w) = writer {
                match line {
                    Line::Sample(s) => w.sample(&s)?,
                    Line::Event(e) => w.event(&e)?,
                }
            }
        }
        RecordAction::End => *writer = None,
    }
    Ok(())
}
