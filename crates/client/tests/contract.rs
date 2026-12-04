//! Liveperch against the fake unit (issue #11), in real time:
//! - it reads, stops being read when the unit stops replying, and reads again;
//! - the promise: only `GET`, only the allowed places, never `activePlatform`;
//! - the fake stream key never reaches the record or the window;
//! - one unit not replying does not stop another.
//!
//! The fake unit listens on 127.0.0.1, which only these tests may read (the core's feature
//! `test-on-this-pc`; asked in issue #11).

use liveperch_client::{watch, Http, Update};
use liveperch_core::alert::Thresholds;
use liveperch_core::monitor::Monitor;
use liveperch_core::record::{self, Event, Line};
use liveperch_core::unit::urls_on_this_pc_for_tests;
use liveperch_fake_unit::{Change, FakeUnit, Script, STREAM_KEY_MARKER};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn temp_dir(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("liveperch-client-{}-{test}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Watches `fake` for `how_long` and returns every update.
async fn run(fake: &FakeUnit, records: &Path, how_long: Duration) -> Vec<Update> {
    let updates = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&updates);
    let monitor = Monitor::new("Main", "fake unit", Thresholds::default());
    let watching = watch(Http::new().unwrap(), urls_on_this_pc_for_tests(fake.address().port()), monitor, records.to_path_buf(), move |u| {
        sink.lock().unwrap().push(u)
    });
    // The watch runs until it is dropped.
    assert!(tokio::time::timeout(how_long, watching).await.is_err());
    let updates = updates.lock().unwrap().clone();
    updates
}

fn streaming() -> Script {
    Script::new()
        .at(ms(0), Change::Status("Streaming".into()))
        .at(ms(0), Change::Bitrate(6_000_000))
        .at(ms(0), Change::Duration(Some(60)))
        .at(ms(0), Change::Cache(Some(1)))
}

#[tokio::test]
async fn reads_stops_being_read_and_reads_again_and_keeps_the_promise() {
    let records = temp_dir("drop-and-back");
    let fake = FakeUnit::start(streaming().at(ms(2500), Change::StopReplying).at(ms(7500), Change::Reply)).unwrap();
    let updates = run(&fake, &records, ms(11_000)).await;

    // Read, then not read, then read again, in that order.
    let read: Vec<bool> = updates.iter().map(|u| u.snapshot.numbers.is_some()).collect();
    let first_gap = read.iter().position(|r| !r).expect("never stopped being read");
    assert!(read[..first_gap].iter().all(|r| *r) && first_gap >= 2, "{read:?}");
    let back = first_gap + read[first_gap..].iter().position(|r| *r).expect("never read again");
    assert!(read[back..].iter().all(|r| *r), "{read:?}");
    assert!(updates[first_gap].reading_problem.is_some());
    assert!(updates[first_gap].snapshot.status.is_none(), "not read is not shown as Streaming");
    assert_eq!(updates[0].snapshot.product_name.as_deref(), Some("Blackmagic Streaming Encoder HD"));

    // The record: one file, with "not read" and "read again" around a time without lines.
    let files: Vec<_> = std::fs::read_dir(&records).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    let rec = record::read(&files[0]).unwrap();
    let not_read = rec.lines.iter().position(|l| matches!(l, Line::Event(Event::NotRead { .. }))).expect("no 'not read'");
    let again = rec.lines.iter().position(|l| matches!(l, Line::Event(Event::ReadAgain { .. }))).expect("no 'read again'");
    assert!(not_read < again);
    assert!(rec.lines[not_read..again].iter().all(|l| matches!(l, Line::Event(_))), "no readings inside the gap");
    let pieces = record::range(&rec, record::WallTime(0), record::WallTime(u64::MAX));
    assert!(pieces.iter().any(|p| matches!(p, record::Piece::NotRead { .. })));

    // The promise: GET only, the two places read every second only, never the stream settings.
    let requests = fake.requests();
    assert!(!requests.is_empty());
    for r in &requests {
        assert_eq!(r.method, "GET", "{r:?}");
        assert!(
            r.path == "/control/api/v1/livestreams/0" || r.path == "/control/api/v1/system/product",
            "asked a place that is not allowed: {r:?}"
        );
    }
    // /system/product: once at the start and once after reading again, not while silent.
    let product_at: Vec<Duration> = requests.iter().filter(|r| r.path.ends_with("/system/product")).map(|r| r.at).collect();
    assert_eq!(product_at.len(), 2, "{requests:?}");
    assert!(product_at[0] < ms(500), "{product_at:?}");
    assert!(product_at[1] >= ms(7500), "asked while the unit was silent: {product_at:?}");

    // The fake stream key is nowhere: not in the record, not in what the window gets.
    for file in &files {
        assert!(!std::fs::read_to_string(file).unwrap().contains(STREAM_KEY_MARKER));
    }
    for u in &updates {
        assert!(!serde_json::to_string(u).unwrap().contains(STREAM_KEY_MARKER));
    }
    std::fs::remove_dir_all(&records).unwrap();
}

#[tokio::test]
async fn one_unit_not_replying_does_not_stop_another() {
    let records = temp_dir("two-units");
    let silent = FakeUnit::start(Script::new().at(ms(0), Change::StopReplying)).unwrap();
    let fine = FakeUnit::start(streaming()).unwrap();
    let (silent_updates, fine_updates) = tokio::join!(run(&silent, &records, ms(4500)), run(&fine, &records, ms(4500)));
    assert!(silent_updates.iter().all(|u| u.snapshot.numbers.is_none()));
    let read = fine_updates.iter().filter(|u| u.snapshot.numbers.is_some()).count();
    assert!(read >= 4, "the other unit was read only {read} times");
    std::fs::remove_dir_all(&records).unwrap();
}
