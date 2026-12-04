//! Watching one unit (issue #11): the record lines and the window's snapshot, with the time set
//! by the test.

use liveperch_core::alert::{Kind, Thresholds};
use liveperch_core::monitor::{Monitor, RecordAction};
use liveperch_core::reading::{Livestream, UnitStatus};
use liveperch_core::record::{Event, Line, WallTime};
use liveperch_core::state::Mark;
use std::time::{Duration, Instant};

fn live(status: UnitStatus, cache: u64) -> Livestream {
    let duration = (status != UnitStatus::Idle).then_some(10);
    Livestream { status, bitrate: 5_000_000, duration, cache: Some(cache) }
}

struct Run {
    monitor: Monitor,
    t0: Instant,
}

impl Run {
    fn new() -> Run {
        Run { monitor: Monitor::new("Main", "192.0.2.21", Thresholds::default()), t0: Instant::now() }
    }

    /// Second `s`: a reading (or none), then the tick. Returns every record action.
    fn second(&mut self, s: u64, reading: Option<Livestream>) -> Vec<RecordAction> {
        let at = self.t0 + Duration::from_secs(s);
        let wall = WallTime(s * 1000);
        let mut actions = match reading {
            Some(r) => self.monitor.reading(at, wall, r),
            None => Vec::new(),
        };
        actions.extend(self.monitor.tick(at, wall));
        actions
    }
}

fn events(actions: &[RecordAction]) -> Vec<&Event> {
    actions
        .iter()
        .filter_map(|a| match a {
            RecordAction::Add(Line::Event(e)) => Some(e),
            _ => None,
        })
        .collect()
}

fn samples(actions: &[RecordAction]) -> usize {
    actions.iter().filter(|a| matches!(a, RecordAction::Add(Line::Sample(_)))).count()
}

#[test]
fn nothing_is_recorded_while_idle() {
    let mut run = Run::new();
    assert!(run.second(0, Some(live(UnitStatus::Idle, 0))).is_empty());
    assert!(run.second(1, Some(live(UnitStatus::Idle, 0))).is_empty());
}

#[test]
fn a_stream_starts_a_file_and_idle_ends_it() {
    let mut run = Run::new();
    run.second(0, Some(live(UnitStatus::Idle, 0)));
    let a = run.second(1, Some(live(UnitStatus::Streaming, 0)));
    assert!(matches!(&a[0], RecordAction::Start(h) if h.started_at == WallTime(1000) && h.unit_name == "Main"));
    assert_eq!(
        events(&a),
        vec![&Event::StatusChanged { t: WallTime(1000), from: "Idle".into(), to: "Streaming".into() }]
    );
    assert_eq!(samples(&a), 1);
    assert_eq!(samples(&run.second(2, Some(live(UnitStatus::Streaming, 0)))), 1);
    let a = run.second(3, Some(live(UnitStatus::Idle, 0)));
    assert_eq!(samples(&a), 1, "the Idle reading is the file's last line");
    assert_eq!(a.last(), Some(&RecordAction::End));
    assert!(run.second(4, Some(live(UnitStatus::Idle, 0))).is_empty());
}

#[test]
fn opened_while_streaming_starts_a_file_without_a_made_up_change() {
    let mut run = Run::new();
    let a = run.second(0, Some(live(UnitStatus::Streaming, 0)));
    assert!(matches!(a[0], RecordAction::Start(_)));
    assert!(events(&a).is_empty());
}

#[test]
fn a_time_not_read_is_marked_and_has_no_lines() {
    let mut run = Run::new();
    run.second(0, Some(live(UnitStatus::Streaming, 0)));
    run.second(1, Some(live(UnitStatus::Streaming, 0)));
    // No replies from second 2. At second 4 the last reading is 3 seconds old.
    assert!(run.second(2, None).is_empty());
    assert!(run.second(3, None).is_empty());
    let a = run.second(4, None);
    assert_eq!(events(&a)[0], &Event::NotRead { t: WallTime(4000) });
    assert_eq!(samples(&a), 0);
    assert!(!run.monitor.is_read());
    let a = run.second(8, Some(live(UnitStatus::Streaming, 0)));
    assert_eq!(events(&a)[0], &Event::ReadAgain { t: WallTime(8000) });
    assert_eq!(samples(&a), 1);
}

#[test]
fn the_snapshot_drops_the_numbers_once_not_read() {
    let mut run = Run::new();
    run.second(0, Some(live(UnitStatus::Streaming, 12)));
    let now = run.t0 + Duration::from_millis(2999);
    let snap = run.monitor.snapshot(now, WallTime(2999));
    assert_eq!(snap.status.as_deref(), Some("Streaming"));
    assert_eq!(snap.numbers.as_ref().map(|n| n.cache), Some(Some(12)));

    let snap = run.monitor.snapshot(run.t0 + Duration::from_secs(5), WallTime(5000));
    assert_eq!(snap.status, None);
    assert_eq!(snap.numbers, None, "old numbers are not shown as current");
    assert_eq!(snap.since_last_reading_ms, Some(5000));
    assert_eq!(snap.road.mark, Mark::NotYet);
}

#[test]
fn notices_go_to_the_record_and_the_snapshot() {
    let mut run = Run::new();
    run.second(0, Some(live(UnitStatus::Streaming, 0)));
    let a = run.second(1, Some(live(UnitStatus::Streaming, 85)));
    let raised: Vec<_> = events(&a).into_iter().filter(|e| matches!(e, Event::NoticeRaised { .. })).collect();
    assert!(!raised.is_empty());
    let snap = run.monitor.snapshot(run.t0 + Duration::from_secs(1), WallTime(1000));
    assert!(snap.notices.iter().any(|n| n.kind == Kind::CacheVeryHigh && !n.acknowledged));

    let a = run.monitor.acknowledge(Kind::CacheVeryHigh, WallTime(1500));
    assert!(matches!(events(&a)[0], Event::Acknowledged { .. }));
    let snap = run.monitor.snapshot(run.t0 + Duration::from_secs(1), WallTime(1000));
    assert!(snap.notices.iter().any(|n| n.kind == Kind::CacheVeryHigh && n.acknowledged));
}

#[test]
fn the_snapshot_is_plain_json_for_the_window() {
    let mut run = Run::new();
    run.second(0, Some(live(UnitStatus::Unknown("Busy".into()), 3)));
    let json = serde_json::to_string(&run.monitor.snapshot(run.t0, WallTime(0))).unwrap();
    assert!(json.contains(r#""status":"Busy""#), "{json}");
    assert!(json.contains(r#""mark":"not_yet""#), "{json}");
}
