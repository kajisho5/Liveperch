//! Notices outside the window (issue #14): when the sound plays, "I have seen this", the tray
//! mark's shape, and the settings, which start with everything off.

use liveperch_core::alert::{Level, Thresholds};
use liveperch_core::monitor::{Monitor, RIGHT_NOW_AGAIN_AFTER};
use liveperch_core::reading::{Livestream, UnitStatus};
use liveperch_core::record::WallTime;
use liveperch_core::screen::{NotReadBecause, TrayShape};
use liveperch_core::settings::{self, Settings};
use liveperch_core::state::Mark;
use std::time::{Duration, Instant};

fn live(status: UnitStatus, cache: u64) -> Livestream {
    Livestream { status, bitrate: 6_000_000, duration: Some(10), cache: Some(cache) }
}

/// Reads one unit once a second and keeps the sound of each second.
struct Run {
    monitor: Monitor,
    t0: Instant,
    chimes: Vec<(u64, Level)>,
}

impl Run {
    fn new() -> Run {
        Run { monitor: Monitor::new("Main", "192.0.2.21", Thresholds::default()), t0: Instant::now(), chimes: Vec::new() }
    }

    fn second(&mut self, s: u64, reading: Option<Livestream>) {
        let (at, wall) = (self.t0 + Duration::from_secs(s), WallTime(s * 1000));
        match reading {
            Some(r) => {
                self.monitor.reading(at, wall, r);
            }
            None => self.monitor.failed(NotReadBecause::NoReply),
        }
        self.monitor.tick(at, wall);
        if let Some(level) = self.monitor.chime() {
            self.chimes.push((s, level));
        }
    }
}

#[test]
fn nothing_plays_while_all_is_well() {
    let mut run = Run::new();
    for s in 0..120 {
        run.second(s, Some(live(UnitStatus::Streaming, 1)));
    }
    assert!(run.chimes.is_empty());
}

#[test]
fn look_at_this_plays_once_when_raised() {
    let mut run = Run::new();
    for s in 0..30 {
        run.second(s, Some(live(UnitStatus::Streaming, 2)));
    }
    // The cache rises by 10 points and then stays: "look at this", raised once.
    for s in 30..150 {
        run.second(s, Some(live(UnitStatus::Streaming, 2 + (s - 29).min(10))));
    }
    assert_eq!(run.chimes.len(), 1, "{:?}", run.chimes);
    assert_eq!(run.chimes[0].1, Level::LookAtThis);
}

#[test]
fn right_now_plays_again_until_it_is_acknowledged() {
    let mut run = Run::new();
    for s in 0..10 {
        run.second(s, Some(live(UnitStatus::Streaming, 1)));
    }
    for s in 10..100 {
        run.second(s, Some(live(UnitStatus::Interrupted, 1)));
    }
    let again = RIGHT_NOW_AGAIN_AFTER.as_secs();
    let seconds: Vec<u64> = run.chimes.iter().map(|(s, _)| *s).collect();
    assert_eq!(seconds, vec![10, 10 + again, 10 + 2 * again], "{:?}", run.chimes);
    assert!(run.chimes.iter().all(|(_, l)| *l == Level::RightNow));

    // "I have seen this": no more sound while it stays on, and the mark stays.
    let snap = run.monitor.snapshot(run.t0 + Duration::from_secs(99), WallTime(99_000));
    assert!(snap.unacknowledged);
    run.monitor.acknowledge_all(WallTime(99_000));
    run.chimes.clear();
    for s in 100..200 {
        run.second(s, Some(live(UnitStatus::Interrupted, 1)));
    }
    assert!(run.chimes.is_empty(), "{:?}", run.chimes);
    let snap = run.monitor.snapshot(run.t0 + Duration::from_secs(199), WallTime(199_000));
    assert!(!snap.unacknowledged);
    assert_eq!(snap.road.mark, Mark::Stopped, "the mark stays until it recovers");
}

#[test]
fn not_read_while_streaming_plays_look_at_this() {
    let mut run = Run::new();
    for s in 0..10 {
        run.second(s, Some(live(UnitStatus::Streaming, 1)));
    }
    for s in 10..60 {
        run.second(s, None);
    }
    assert_eq!(run.chimes.iter().map(|(_, l)| *l).collect::<Vec<_>>(), vec![Level::LookAtThis]);
}

#[test]
fn the_tray_takes_the_worst_mark() {
    use Mark::*;
    assert_eq!(TrayShape::of([Normal, Normal]), TrayShape::Plain);
    assert_eq!(TrayShape::of([Normal, NotYet]), TrayShape::NotYet);
    assert_eq!(TrayShape::of([NotYet, Reconnecting]), TrayShape::LookAtThis);
    assert_eq!(TrayShape::of([LookAtThis, Stopped, Normal]), TrayShape::Stopped);
    assert_eq!(TrayShape::of([]), TrayShape::NotYet, "no unit: nothing is read");
}

#[test]
fn settings_start_off_and_round_trip() {
    assert_eq!(Settings::default(), Settings { sound: false, tray: false });
    let dir = std::env::temp_dir().join(format!("liveperch-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.json");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(liveperch_core::store::copy_path(&path));
    assert_eq!(settings::load(&path).value, None, "no file: everything off");
    let on = Settings { sound: true, tray: false };
    settings::save(&path, &on).unwrap();
    assert_eq!(settings::load(&path).value, Some(on));
    assert!(settings::from_json(r#"{"format":2,"sound":true,"tray":true}"#).is_err());
    assert!(settings::from_json(r#"{"format":1,"sound":true,"tray":true,"popup":true}"#).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
