//! A made-up unit that answers the way Blackmagic's official documents say a unit does.
//!
//! It is for tests only and is never part of the app. It is built from the official REST API
//! document (January 2026), not from a real unit, so a test that passes here can still fail on a
//! real unit.
//!
//! - It listens on this PC only (`127.0.0.1`), on a port the system picks.
//! - It answers `GET /control/api/v1/system/product`, `/livestreams/0` and `/event/list` in the
//!   document's shape. Nothing changes by itself: every change comes from the [`Script`], so no
//!   behaviour of a real unit is guessed.
//! - It writes down every request it gets (verb and path), whatever it is, so tests can check
//!   that Liveperch only reads.
//! - `/livestreams/0/activePlatform` returns a stream key with the marker [`STREAM_KEY_MARKER`]
//!   in it, so tests can check it never reaches a record or the window.
//! - The WebSocket is not here: its URL is not in the document (added after M0, issue #2).

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Text inside the fake stream key. If it shows up anywhere but here, the key leaked.
pub const STREAM_KEY_MARKER: &str = "LIVEPERCH-FAKE-STREAM-KEY-DO-NOT-KEEP";

/// The entry of the REST API, as in the document.
const API_ROOT: &str = "/control/api/v1";

/// One change in a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The status word. Any text, so a word outside the document can be tried too.
    Status(String),
    Bitrate(u64),
    /// `None`: `cache` is left out of the reply.
    Cache(Option<u64>),
    /// `None`: `duration` is left out. The document leaves it out while Idle, which the fake
    /// does on its own; this is for other cases.
    Duration(Option<u64>),
    /// Stop answering: requests are taken and written down, but no reply is sent.
    StopReplying,
    /// Answer again.
    Reply,
    /// Answer `404 Not Found` to every request, as a device without the REST API might (for the
    /// units screen, issue #13). How a real unit with software before 3.4 answers is not known.
    NoRestApi,
}

/// What the fake unit does, and when, counted from its start.
#[derive(Debug, Clone, Default)]
pub struct Script {
    steps: Vec<(Duration, Change)>,
}

impl Script {
    pub fn new() -> Script {
        Script::default()
    }

    /// Adds a change that happens `at` after the start.
    pub fn at(mut self, at: Duration, change: Change) -> Script {
        self.steps.push((at, change));
        self.steps.sort_by_key(|(at, _)| *at);
        self
    }
}

/// What the fake unit answers at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub status: String,
    pub bitrate: u64,
    pub cache: Option<u64>,
    pub duration: Option<u64>,
    pub replying: bool,
    pub rest_api: bool,
}

impl State {
    /// Before any change: the examples of the document (Idle, 123456789, 7, 1234).
    fn start() -> State {
        State { status: "Idle".into(), bitrate: 123_456_789, cache: Some(7), duration: Some(1234), replying: true, rest_api: true }
    }

    fn apply(&mut self, change: &Change) {
        match change {
            Change::Status(s) => self.status = s.clone(),
            Change::Bitrate(b) => self.bitrate = *b,
            Change::Cache(c) => self.cache = *c,
            Change::Duration(d) => self.duration = *d,
            Change::StopReplying => self.replying = false,
            Change::Reply => self.replying = true,
            Change::NoRestApi => self.rest_api = false,
        }
    }
}

/// A request the fake unit got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    /// The path as sent, query included.
    pub path: String,
    /// When it came, on the fake unit's clock.
    pub at: Duration,
}

/// Where the fake unit's time comes from.
#[derive(Debug)]
enum Clock {
    /// Real time since the start.
    Real(Instant),
    /// Set by the test with [`FakeUnit::go_to`].
    Set(Mutex<Duration>),
}

#[derive(Debug)]
struct Shared {
    script: Script,
    clock: Clock,
    requests: Mutex<Vec<Request>>,
    stopping: AtomicBool,
}

impl Shared {
    fn now(&self) -> Duration {
        match &self.clock {
            Clock::Real(start) => start.elapsed(),
            Clock::Set(at) => *lock(at),
        }
    }

    fn state(&self) -> State {
        let now = self.now();
        let mut state = State::start();
        for (_, change) in self.script.steps.iter().take_while(|(at, _)| *at <= now) {
            state.apply(change);
        }
        state
    }
}

/// A poisoned lock only means another test thread panicked; the data is still whole.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A running fake unit. It stops when dropped.
#[derive(Debug)]
pub struct FakeUnit {
    address: SocketAddr,
    shared: Arc<Shared>,
    server: Option<JoinHandle<()>>,
}

impl FakeUnit {
    /// Starts with real time: the script runs as time passes.
    pub fn start(script: Script) -> io::Result<FakeUnit> {
        FakeUnit::start_with(script, Clock::Real(Instant::now()))
    }

    /// Starts at time 0, and stays there until [`FakeUnit::go_to`].
    pub fn start_paused(script: Script) -> io::Result<FakeUnit> {
        FakeUnit::start_with(script, Clock::Set(Mutex::new(Duration::ZERO)))
    }

    fn start_with(script: Script, clock: Clock) -> io::Result<FakeUnit> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared { script, clock, requests: Mutex::new(Vec::new()), stopping: AtomicBool::new(false) });
        let server_shared = Arc::clone(&shared);
        let server = thread::spawn(move || serve(listener, server_shared));
        Ok(FakeUnit { address, shared, server: Some(server) })
    }

    /// `127.0.0.1` and the port it listens on.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Sets the time of a fake unit started with [`FakeUnit::start_paused`].
    ///
    /// # Panics
    /// If it was started with real time.
    pub fn go_to(&self, at: Duration) {
        match &self.shared.clock {
            Clock::Set(now) => *lock(now) = at,
            Clock::Real(_) => panic!("this fake unit runs on real time"),
        }
    }

    /// What it answers now.
    pub fn state(&self) -> State {
        self.shared.state()
    }

    /// Every request so far, in the order they came.
    pub fn requests(&self) -> Vec<Request> {
        lock(&self.shared.requests).clone()
    }
}

impl Drop for FakeUnit {
    fn drop(&mut self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
        // Wake the accepting thread. If this fails the listener is already gone.
        if TcpStream::connect(self.address).is_ok() {
            if let Some(server) = self.server.take() {
                let _joined = server.join();
            }
        }
    }
}

fn serve(listener: TcpListener, shared: Arc<Shared>) {
    for stream in listener.incoming() {
        if shared.stopping.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else { continue };
        let shared = Arc::clone(&shared);
        // One thread a connection, so a request left without a reply does not hold up others.
        thread::spawn(move || {
            // The test that reads the reply sees any failure here; nothing more to do with it.
            let _ = answer(stream, &shared);
        });
    }
}

fn answer(mut stream: TcpStream, shared: &Shared) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let Some(head) = read_head(&mut stream)? else { return Ok(()) };
    let mut words = head.lines().next().unwrap_or_default().split(' ');
    let method = words.next().unwrap_or_default().to_owned();
    let path = words.next().unwrap_or_default().to_owned();
    lock(&shared.requests).push(Request { method: method.clone(), path: path.clone(), at: shared.now() });

    // Not replying: hold the connection until replying again or stopping, then close it
    // without a word.
    if !shared.state().replying {
        while !shared.state().replying && !shared.stopping.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(20));
        }
        return stream.shutdown(Shutdown::Both);
    }

    let (code, body) = reply(&method, &path, &shared.state());
    let text = format!(
        "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(text.as_bytes())?;
    stream.flush()
}

/// The request line and headers, up to the empty line. `None` if the other side closed first.
fn read_head(stream: &mut TcpStream) -> io::Result<Option<String>> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte)? == 0 {
            return Ok(None);
        }
        head.push(byte[0]);
        if head.len() > 16 * 1024 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "request head too long"));
        }
    }
    Ok(Some(String::from_utf8_lossy(&head).into_owned()))
}

fn reply(method: &str, path: &str, state: &State) -> (&'static str, String) {
    if method != "GET" {
        // A real unit has PUT and other verbs. The fake one never acts on them.
        return ("405 Method Not Allowed", String::new());
    }
    let Some(place) = path.strip_prefix(API_ROOT).filter(|_| state.rest_api) else {
        return ("404 Not Found", String::new());
    };
    match place {
        "/livestreams/0" => ("200 OK", livestream(state)),
        "/system/product" => (
            "200 OK",
            serde_json::json!({
                "deviceName": "Example Live",
                "productName": "Blackmagic Streaming Encoder HD",
                "softwareVersion": "3.4",
            })
            .to_string(),
        ),
        // The properties the document lists for the WebSocket.
        "/event/list" => (
            "200 OK",
            serde_json::json!({
                "events": ["/system", "/system/product", "/livestreams/0", "/livestreams/0/activePlatform", "/livestreams/platforms"],
            })
            .to_string(),
        ),
        "/livestreams/0/activePlatform" => (
            "200 OK",
            serde_json::json!({
                "platform": "Example Live",
                "server": "Custom",
                "key": format!("{STREAM_KEY_MARKER}-key"),
                "passphrase": format!("{STREAM_KEY_MARKER}-passphrase"),
                "quality": "Streaming High",
                "url": format!("rtmp://192.0.2.200/live/{STREAM_KEY_MARKER}"),
            })
            .to_string(),
        ),
        _ => ("404 Not Found", String::new()),
    }
}

fn livestream(state: &State) -> String {
    let mut body = serde_json::Map::new();
    body.insert("status".into(), state.status.clone().into());
    body.insert("bitrate".into(), state.bitrate.into());
    body.insert("effectiveVideoFormat".into(), "1920x1080p30".into());
    // The document: "Absent if livestream is idle."
    if state.status != "Idle" {
        if let Some(d) = state.duration {
            body.insert("duration".into(), d.into());
        }
    }
    if let Some(c) = state.cache {
        body.insert("cache".into(), c.into());
    }
    serde_json::Value::Object(body).to_string()
}
