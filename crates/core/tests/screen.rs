//! What the main window shows (issue #12): the road, the top sentence and the graph, decided by
//! the core with the time set by the test.

use liveperch_core::alert::{Level, Thresholds};
use liveperch_core::monitor::{Monitor, Snapshot};
use liveperch_core::reading::{Livestream, UnitStatus};
use liveperch_core::record::WallTime;
use liveperch_core::screen::{NotReadBecause, Situation, Tone, GRAPH_SPAN};
use liveperch_core::state::{Line, Mark};
use std::time::{Duration, Instant};

fn live(status: UnitStatus, cache: Option<u64>) -> Livestream {
    let duration = (status != UnitStatus::Idle).then_some(10);
    Livestream { status, bitrate: 6_000_000, duration, cache }
}

fn streaming(cache: u64) -> Livestream {
    live(UnitStatus::Streaming, Some(cache))
}

/// A unit read once a second, with the time set by the test. Wall time is the second × 1000.
struct Run {
    monitor: Monitor,
    t0: Instant,
    last: u64,
}

impl Run {
    fn new() -> Run {
        Run { monitor: Monitor::new("Main", "192.0.2.21", Thresholds::default()), t0: Instant::now(), last: 0 }
    }

    fn at(&self, s: u64) -> (Instant, WallTime) {
        (self.t0 + Duration::from_secs(s), WallTime(s * 1000))
    }

    /// Second `s`: a reading (or a failed attempt), then the tick.
    fn second(&mut self, s: u64, reading: Option<Livestream>) {
        let (at, wall) = self.at(s);
        match reading {
            Some(r) => {
                self.monitor.reading(at, wall, r);
            }
            None => self.monitor.failed(NotReadBecause::NoReply),
        }
        self.monitor.tick(at, wall);
        self.last = s;
    }

    /// Seconds `from..to`, each with `reading(s)`.
    fn seconds(&mut self, from: u64, to: u64, reading: impl Fn(u64) -> Option<Livestream>) {
        for s in from..to {
            self.second(s, reading(s));
        }
    }

    fn snap(&self) -> Snapshot {
        let (at, wall) = self.at(self.last);
        self.monitor.snapshot(at, wall)
    }
}

#[test]
fn streaming_with_a_still_cache_is_calm_and_white() {
    let mut run = Run::new();
    run.seconds(0, 20, |_| Some(streaming(1)));
    let snap = run.snap();
    assert_eq!(snap.situation, Situation::Calm);
    assert_eq!((snap.road.into_cache, snap.road.out, snap.road.mark, snap.road.tone), (Line::WhiteSolid, Line::WhiteSolid, Mark::Normal, Tone::Plain));
    assert_eq!(snap.graph.runs.len(), 1);
    assert_eq!(snap.graph.runs[0].len(), 20);
    assert!(snap.graph.marks.is_empty());
    assert!(snap.graph.runs[0].iter().all(|p| p.tone == Tone::Plain));
}

#[test]
fn a_rising_cache_turns_the_road_amber_and_says_from_where() {
    let mut run = Run::new();
    run.seconds(0, 30, |_| Some(streaming(2)));
    // From second 30, one point a second: 10 points in 10 seconds raise "the cache rose".
    run.seconds(30, 45, |s| Some(streaming(2 + (s - 29))));
    let snap = run.snap();
    match snap.situation {
        Situation::CacheNotice { level, low, low_at, high, now, full_in_ms } => {
            assert_eq!(level, Level::LookAtThis);
            assert_eq!((low, low_at), (2, WallTime(29_000)), "the latest time it was lowest");
            assert_eq!((high, now), (17, 17));
            assert!(full_in_ms.is_some(), "it is rising");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!((snap.road.out, snap.road.mark, snap.road.tone), (Line::AmberDashed, Mark::LookAtThis, Tone::Amber));
    assert_eq!(snap.road.into_cache, Line::WhiteSolid, "the unit still sends into its cache");
    assert_eq!(snap.graph.marks.len(), 1);
    assert_eq!(snap.graph.marks[0].level, Level::LookAtThis);
    let points = &snap.graph.runs[0];
    assert_eq!(points.first().unwrap().tone, Tone::Plain);
    assert_eq!(points.last().unwrap().tone, Tone::Amber);
}

#[test]
fn a_right_now_notice_while_streaming_is_red() {
    let mut run = Run::new();
    run.seconds(0, 5, |_| Some(streaming(85)));
    let snap = run.snap();
    assert_eq!((snap.road.out, snap.road.mark, snap.road.tone), (Line::RedDashed, Mark::Stopped, Tone::Red));
    assert!(matches!(snap.situation, Situation::CacheNotice { level: Level::RightNow, .. }));
}

#[test]
fn interrupted_says_since_when_liveperch_saw_the_change() {
    let mut run = Run::new();
    run.seconds(0, 10, |_| Some(streaming(5)));
    run.seconds(10, 48, |_| Some(live(UnitStatus::Interrupted, Some(5))));
    let snap = run.snap();
    assert_eq!(
        snap.situation,
        Situation::Interrupted { since: Some(WallTime(10_000)), for_ms: Some(37_000), cache: Some(5), full_in_ms: None }
    );
    assert_eq!((snap.road.out, snap.road.mark, snap.road.tone), (Line::RedDashed, Mark::Stopped, Tone::Red));
    assert_eq!(snap.graph.marks.len(), 1);
    assert_eq!(snap.graph.marks[0].level, Level::RightNow);
}

#[test]
fn interrupted_at_the_first_reading_has_no_since() {
    let mut run = Run::new();
    run.seconds(0, 5, |_| Some(live(UnitStatus::Interrupted, Some(5))));
    assert!(matches!(run.snap().situation, Situation::Interrupted { since: None, for_ms: None, .. }));
}

#[test]
fn a_change_inside_a_time_not_read_has_no_since() {
    let mut run = Run::new();
    run.seconds(0, 10, |_| Some(streaming(5)));
    run.seconds(10, 20, |_| None);
    run.seconds(20, 25, |_| Some(live(UnitStatus::Interrupted, Some(5))));
    assert!(matches!(run.snap().situation, Situation::Interrupted { since: None, .. }));
}

#[test]
fn flushing_compares_the_cache_with_when_it_began() {
    let mut run = Run::new();
    run.seconds(0, 10, |_| Some(streaming(20)));
    run.seconds(10, 20, |s| Some(live(UnitStatus::Flushing, Some(20 - (s - 10) * 2))));
    let snap = run.snap();
    assert_eq!(
        snap.situation,
        Situation::Flushing { since: Some(WallTime(10_000)), cache_then: Some(20), cache_now: Some(2), going_down: true }
    );
    assert_eq!((snap.road.out, snap.road.mark, snap.road.tone), (Line::AmberDashed, Mark::LookAtThis, Tone::Amber));
    assert!(snap.graph.marks.iter().any(|m| m.t == WallTime(10_000) && m.level == Level::LookAtThis));
}

#[test]
fn flushing_with_a_cache_that_is_not_lower_does_not_say_going_down() {
    let mut run = Run::new();
    run.seconds(0, 3, |_| Some(streaming(5)));
    run.seconds(3, 6, |_| Some(live(UnitStatus::Flushing, Some(30))));
    assert!(matches!(run.snap().situation, Situation::Flushing { going_down: false, .. }));
}

#[test]
fn not_read_after_streaming_is_dotted_and_says_why_and_since_when() {
    let mut run = Run::new();
    run.seconds(0, 10, |_| Some(streaming(5)));
    run.seconds(10, 20, |_| None);
    let snap = run.snap();
    assert_eq!(
        snap.situation,
        Situation::NotRead {
            last_read_at: WallTime(9_000),
            last_status: "Streaming".into(),
            for_ms: 10_000,
            look: true,
            because: Some(NotReadBecause::NoReply),
        }
    );
    assert_eq!((snap.road.into_cache, snap.road.out, snap.road.mark), (Line::Dotted, Line::Dotted, Mark::NotYet), "not red: it is not known");
    assert_eq!(snap.numbers, None);
    // The "not read while streaming" notice is marked where it was raised.
    assert!(snap.graph.marks.iter().any(|m| m.t == WallTime(12_000) && m.level == Level::LookAtThis));
}

#[test]
fn not_read_after_idle_is_not_a_notice() {
    let mut run = Run::new();
    run.seconds(0, 5, |_| Some(live(UnitStatus::Idle, Some(0))));
    run.seconds(5, 10, |_| None);
    assert!(matches!(run.snap().situation, Situation::NotRead { look: false, .. }));
}

#[test]
fn never_read_says_why() {
    let mut run = Run::new();
    run.seconds(0, 4, |_| None);
    let snap = run.snap();
    assert_eq!(snap.situation, Situation::NeverRead { because: Some(NotReadBecause::NoReply) });
    assert!(snap.graph.runs.is_empty());
}

#[test]
fn the_graph_is_cut_where_the_unit_was_not_read_and_the_colour_of_the_last_point_stays() {
    let mut run = Run::new();
    run.seconds(0, 10, |_| Some(streaming(85)));
    run.seconds(10, 20, |_| None);
    run.seconds(20, 25, |_| Some(streaming(1)));
    let snap = run.snap();
    assert_eq!(snap.graph.runs.len(), 2, "not joined across the time not read");
    assert_eq!(snap.graph.runs[0].last().unwrap().t, WallTime(9_000));
    assert_eq!(snap.graph.runs[1].first().unwrap().t, WallTime(20_000));
    assert_eq!(snap.graph.runs[0].last().unwrap().tone, Tone::Red, "not repainted by the seconds not read");
}

#[test]
fn the_graph_keeps_ten_minutes() {
    let mut run = Run::new();
    let span = GRAPH_SPAN.as_secs();
    run.seconds(0, span + 60, |_| Some(streaming(1)));
    let snap = run.snap();
    assert_eq!(snap.graph.to, WallTime((span + 59) * 1000));
    assert_eq!(snap.graph.from, WallTime(59_000));
    assert_eq!(snap.graph.runs[0].first().unwrap().t, WallTime(59_000));
}

#[test]
fn idle_and_unknown_words_are_never_shown_as_normal() {
    let mut run = Run::new();
    run.seconds(0, 3, |_| Some(live(UnitStatus::Idle, Some(0))));
    let snap = run.snap();
    assert_eq!(snap.situation, Situation::Idle);
    assert_eq!((snap.road.into_cache, snap.road.out, snap.road.mark), (Line::Dotted, Line::Dotted, Mark::NotYet));

    let mut run = Run::new();
    run.seconds(0, 3, |_| Some(live(UnitStatus::Unknown("Busy".into()), Some(0))));
    let snap = run.snap();
    assert_eq!(snap.situation, Situation::UnknownWord { word: "Busy".into() });
    assert_ne!(snap.road.mark, Mark::Normal);
}

#[test]
fn a_unit_without_cache_says_so() {
    let mut run = Run::new();
    run.seconds(0, 3, |_| Some(live(UnitStatus::Streaming, None)));
    assert_eq!(run.snap().situation, Situation::CacheNotReturned);
}

#[test]
fn connecting_is_amber_with_its_own_mark() {
    let mut run = Run::new();
    run.seconds(0, 3, |_| Some(live(UnitStatus::Idle, Some(0))));
    run.seconds(3, 6, |_| Some(live(UnitStatus::Connecting, Some(0))));
    let snap = run.snap();
    assert_eq!(snap.situation, Situation::Connecting { since: Some(WallTime(3_000)) });
    assert_eq!((snap.road.out, snap.road.mark), (Line::AmberDashed, Mark::Reconnecting));
}
