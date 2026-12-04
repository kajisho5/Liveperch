//! The fake unit answers as its script says, writes down every request, and listens on this PC
//! only (issue #10). Its replies are read with the core's own reader, so they are in the shape
//! the core expects from the official document.

use liveperch_core::reading::{self, UnitStatus};
use liveperch_fake_unit::{Change, FakeUnit, Request, Script, STREAM_KEY_MARKER};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Sends one request and returns the status line and the body. `None` if no reply came within
/// `wait`.
fn send(fake: &FakeUnit, method: &str, path: &str, wait: Duration) -> Option<(String, String)> {
    let mut stream = TcpStream::connect(fake.address()).unwrap();
    stream.set_read_timeout(Some(wait)).unwrap();
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n", fake.address()).unwrap();
    let mut text = String::new();
    match stream.read_to_string(&mut text) {
        Ok(_) if !text.is_empty() => {}
        _ => return None,
    }
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    Some((head.lines().next().unwrap().to_owned(), body.to_owned()))
}

fn get(fake: &FakeUnit, path: &str) -> (String, String) {
    send(fake, "GET", path, Duration::from_secs(5)).expect("no reply")
}

#[test]
fn it_listens_on_this_pc_only() {
    let fake = FakeUnit::start(Script::new()).unwrap();
    assert!(fake.address().ip().is_loopback());
}

#[test]
fn the_three_places_answer_in_the_shape_of_the_document() {
    let fake = FakeUnit::start(Script::new()).unwrap();

    let (status, body) = get(&fake, "/control/api/v1/livestreams/0");
    assert_eq!(status, "HTTP/1.1 200 OK");
    let live = reading::livestream(&body).unwrap();
    assert_eq!(live.status, UnitStatus::Idle);
    assert_eq!(live.duration, None, "the document leaves duration out while Idle");

    let (_, body) = get(&fake, "/control/api/v1/system/product");
    let product = reading::product(&body).unwrap();
    assert_eq!(product.product_name.as_deref(), Some("Blackmagic Streaming Encoder HD"));

    let (_, body) = get(&fake, "/control/api/v1/event/list");
    assert!(body.contains(r#""/livestreams/0""#));
}

#[test]
fn the_script_changes_the_replies() {
    let script = Script::new()
        .at(ms(1000), Change::Status("Streaming".into()))
        .at(ms(1000), Change::Bitrate(6_000_000))
        .at(ms(1000), Change::Duration(Some(1)))
        .at(ms(1000), Change::Cache(Some(0)))
        .at(ms(5000), Change::Cache(Some(30)))
        .at(ms(8000), Change::Status("Interrupted".into()))
        .at(ms(9000), Change::Cache(None))
        .at(ms(10000), Change::Status("Flushing".into()))
        .at(ms(11000), Change::Status("Busy".into()));
    let fake = FakeUnit::start_paused(script).unwrap();
    let live = |fake: &FakeUnit| reading::livestream(&get(fake, "/control/api/v1/livestreams/0").1).unwrap();

    assert_eq!(live(&fake).status, UnitStatus::Idle);
    fake.go_to(ms(999));
    assert_eq!(live(&fake).status, UnitStatus::Idle);
    fake.go_to(ms(1000));
    let r = live(&fake);
    assert_eq!((r.status, r.bitrate, r.duration, r.cache), (UnitStatus::Streaming, 6_000_000, Some(1), Some(0)));
    fake.go_to(ms(5000));
    assert_eq!(live(&fake).cache, Some(30));
    fake.go_to(ms(8000));
    assert_eq!(live(&fake).status, UnitStatus::Interrupted);
    fake.go_to(ms(9000));
    assert_eq!(live(&fake).cache, None, "cache left out of the reply");
    fake.go_to(ms(10000));
    assert_eq!(live(&fake).status, UnitStatus::Flushing);
    fake.go_to(ms(11000));
    assert_eq!(live(&fake).status, UnitStatus::Unknown("Busy".into()));
}

#[test]
fn it_can_stop_replying_and_reply_again() {
    let script = Script::new().at(ms(1000), Change::StopReplying).at(ms(2000), Change::Reply);
    let fake = FakeUnit::start_paused(script).unwrap();
    fake.go_to(ms(1000));
    assert_eq!(send(&fake, "GET", "/control/api/v1/livestreams/0", ms(300)), None);
    fake.go_to(ms(2000));
    assert_eq!(get(&fake, "/control/api/v1/livestreams/0").0, "HTTP/1.1 200 OK");
    // The request without a reply was written down too, with the time it came.
    let at: Vec<Duration> = fake.requests().iter().map(|r| r.at).collect();
    assert_eq!(at, vec![ms(1000), ms(2000)]);
}

#[test]
fn on_real_time_the_script_runs_by_itself() {
    let fake = FakeUnit::start(Script::new().at(ms(200), Change::Status("Streaming".into()))).unwrap();
    std::thread::sleep(ms(400));
    assert_eq!(fake.state().status, "Streaming");
}

#[test]
fn every_request_is_written_down() {
    let fake = FakeUnit::start(Script::new()).unwrap();
    get(&fake, "/control/api/v1/livestreams/0");
    get(&fake, "/control/api/v1/system/product");
    assert_eq!(send(&fake, "PUT", "/control/api/v1/livestreams/0/stop", ms(2000)).unwrap().0, "HTTP/1.1 405 Method Not Allowed");
    assert_eq!(get(&fake, "/somewhere/else").0, "HTTP/1.1 404 Not Found");
    let seen: Vec<(String, String)> = fake.requests().into_iter().map(|r: Request| (r.method, r.path)).collect();
    let expected = [
        ("GET", "/control/api/v1/livestreams/0"),
        ("GET", "/control/api/v1/system/product"),
        ("PUT", "/control/api/v1/livestreams/0/stop"),
        ("GET", "/somewhere/else"),
    ];
    assert_eq!(seen, expected.map(|(m, p)| (m.to_owned(), p.to_owned())));
}

#[test]
fn the_stream_key_carries_the_marker_and_asking_for_it_is_written_down() {
    let fake = FakeUnit::start(Script::new()).unwrap();
    let (_, body) = get(&fake, "/control/api/v1/livestreams/0/activePlatform");
    assert!(body.contains(STREAM_KEY_MARKER));
    assert!(fake.requests().iter().any(|r| r.path.ends_with("/activePlatform")));
    // The other places never carry it.
    for place in ["/livestreams/0", "/system/product", "/event/list"] {
        assert!(!get(&fake, &format!("/control/api/v1{place}")).1.contains(STREAM_KEY_MARKER), "{place}");
    }
}
