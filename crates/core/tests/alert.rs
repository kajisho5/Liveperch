//! The notice rules of docs/design.ja.md chapter 7.2 (issue #8), each tested just before and
//! just after its boundary, with the default (provisional) thresholds. Times are set by the test.

use liveperch_core::alert::{Change, Events, Findings, History, Kind, Level, Thresholds};
use liveperch_core::reading::{Livestream, UnitStatus};
use std::time::{Duration, Instant};

fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

fn streaming(cache: u64) -> Livestream {
    Livestream { status: UnitStatus::Streaming, bitrate: 4_000_000, duration: Some(100), cache: Some(cache) }
}

/// Feeds one reading a second, starting at `t0`, and returns the findings just after the last.
fn feed(t0: Instant, readings: &[Livestream]) -> (History, Findings, Instant) {
    let t = Thresholds::default();
    let mut history = History::default();
    let mut at = t0;
    for (i, r) in readings.iter().enumerate() {
        at = t0 + secs(i as u64);
        history.record(at, r, &t);
    }
    let found = history.findings(at, &t);
    (history, found, at)
}

fn caches(values: &[u64]) -> Vec<Livestream> {
    values.iter().map(|c| streaming(*c)).collect()
}

fn holds(found: &Findings, kind: Kind) -> bool {
    found.holding.contains(&kind)
}

#[test]
fn the_defaults_are_the_table_of_chapter_7_2() {
    let t = Thresholds::default();
    assert_eq!((t.rise_points, t.rise_window), (10, secs(30)));
    assert_eq!((t.sustained_level, t.sustained_for), (25, secs(10)));
    assert_eq!(t.now_level, 80);
    assert_eq!((t.rate_window, t.full_within), (secs(10), secs(60)));
    assert_eq!(t.recover_after, secs(30));
}

#[test]
fn levels() {
    assert_eq!(Kind::CacheRose.level(), Level::LookAtThis);
    assert_eq!(Kind::CacheStayedHigh.level(), Level::LookAtThis);
    assert_eq!(Kind::NotReadWhileStreaming.level(), Level::LookAtThis);
    assert_eq!(Kind::Interrupted.level(), Level::RightNow);
    assert_eq!(Kind::CacheVeryHigh.level(), Level::RightNow);
    assert_eq!(Kind::CacheFillingFast.level(), Level::RightNow);
}

// 1. Look at this: rose by 10 points or more from the lowest of the last 30 seconds.

#[test]
fn rose_by_nine_is_not_enough_ten_is() {
    let t0 = Instant::now();
    let (_, found, _) = feed(t0, &caches(&[2, 2, 5, 11]));
    assert!(!holds(&found, Kind::CacheRose));
    let (_, found, _) = feed(t0, &caches(&[2, 2, 5, 12]));
    assert!(holds(&found, Kind::CacheRose));
}

#[test]
fn the_lowest_counts_only_inside_30_seconds() {
    let t0 = Instant::now();
    // The 0 is 31 seconds before the last reading: outside the window. The lowest inside is 5.
    let mut values = vec![0];
    values.extend(std::iter::repeat_n(5, 30));
    values.push(14);
    let (_, found, _) = feed(t0, &caches(&values));
    assert!(!holds(&found, Kind::CacheRose));
    // 30 seconds before: inside.
    let mut values = vec![0];
    values.extend(std::iter::repeat_n(5, 29));
    values.push(14);
    let (_, found, _) = feed(t0, &caches(&values));
    assert!(holds(&found, Kind::CacheRose));
}

// 2. Look at this: 25 % or more for 10 seconds.

#[test]
fn twenty_five_for_ten_seconds() {
    let t0 = Instant::now();
    // Ten readings of 25 %, one a second: from the first to the last is 9 seconds. Not yet.
    let mut values = vec![24];
    values.extend([25; 10]);
    let (_, found, _) = feed(t0, &caches(&values));
    assert!(!holds(&found, Kind::CacheStayedHigh));
    // Eleven readings: 10 seconds.
    values.push(25);
    let (_, found, _) = feed(t0, &caches(&values));
    assert!(holds(&found, Kind::CacheStayedHigh));
    // 24 is below the level, however long.
    let (_, found, _) = feed(t0, &caches(&[24; 20]));
    assert!(!holds(&found, Kind::CacheStayedHigh));
}

// 3. Right now: the status became Interrupted.

#[test]
fn interrupted() {
    let t0 = Instant::now();
    let mut readings = caches(&[3, 3]);
    let (_, found, _) = feed(t0, &readings);
    assert!(!holds(&found, Kind::Interrupted));
    readings.push(Livestream { status: UnitStatus::Interrupted, bitrate: 0, duration: Some(102), cache: None });
    let (_, found, _) = feed(t0, &readings);
    assert!(holds(&found, Kind::Interrupted));
}

// 4. Right now: 80 % or more.

#[test]
fn seventy_nine_and_eighty() {
    let t0 = Instant::now();
    let (_, found, _) = feed(t0, &caches(&[79]));
    assert!(!holds(&found, Kind::CacheVeryHigh));
    let (_, found, _) = feed(t0, &caches(&[80]));
    assert!(holds(&found, Kind::CacheVeryHigh));
}

// 5. Right now: at the rise of the last 10 seconds, 100 % within 60 seconds.

#[test]
fn full_within_sixty_seconds_at_this_rise() {
    let t0 = Instant::now();
    // 10 -> 20 in 10 s: 1 point a second; 80 points left: 80 s. Not within 60 s.
    let (_, found, _) = feed(t0, &caches(&[10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]));
    assert_eq!(found.full_in_if_it_keeps_rising, Some(secs(80)));
    assert!(!holds(&found, Kind::CacheFillingFast));
    // 30 -> 40 in 10 s: 60 points left: 60 s. Within.
    let (_, found, _) = feed(t0, &caches(&[30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40]));
    assert_eq!(found.full_in_if_it_keeps_rising, Some(secs(60)));
    assert!(holds(&found, Kind::CacheFillingFast));
}

#[test]
fn no_rate_from_less_than_ten_seconds_or_from_a_fall() {
    let t0 = Instant::now();
    // Only 9 seconds of readings: no rate.
    let (_, found, _) = feed(t0, &caches(&[30, 40, 50, 60, 70, 71, 72, 73, 74, 75]));
    assert_eq!(found.full_in_if_it_keeps_rising, None);
    // Falling or flat: no rate.
    let (_, found, _) = feed(t0, &caches(&[40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 39]));
    assert_eq!(found.full_in_if_it_keeps_rising, None);
}

#[test]
fn nothing_is_computed_across_a_time_when_the_unit_was_not_read() {
    let t = Thresholds::default();
    let t0 = Instant::now();
    let mut history = History::default();
    // Read at 0..=10 s with a low cache, then not read for 5 seconds, then read with a high one.
    for i in 0..=10 {
        history.record(t0 + secs(i), &streaming(2), &t);
    }
    for i in 16..=20 {
        history.record(t0 + secs(i), &streaming(40), &t);
    }
    let found = history.findings(t0 + secs(20), &t);
    // A rise of 38 points across the gap would be "rose" and a fast rate. Neither is found.
    assert!(!holds(&found, Kind::CacheRose));
    assert!(!holds(&found, Kind::CacheFillingFast));
    assert_eq!(found.full_in_if_it_keeps_rising, None);
    // And the 5 readings after the gap are not yet 10 seconds of 25 % or more.
    assert!(!holds(&found, Kind::CacheStayedHigh));
}

#[test]
fn readings_without_cache_break_the_run_too() {
    let t = Thresholds::default();
    let t0 = Instant::now();
    let mut history = History::default();
    for i in 0..=10 {
        history.record(t0 + secs(i), &streaming(2), &t);
    }
    history.record(t0 + secs(11), &Livestream { cache: None, ..streaming(0) }, &t);
    history.record(t0 + secs(12), &streaming(30), &t);
    let found = history.findings(t0 + secs(12), &t);
    assert!(!holds(&found, Kind::CacheRose));
}

// Not read while streaming: look at this, never right now.

#[test]
fn not_read_while_streaming() {
    let t = Thresholds::default();
    let t0 = Instant::now();
    let mut history = History::default();
    history.record(t0, &streaming(3), &t);
    let found = history.findings(t0 + Duration::from_millis(2999), &t);
    assert!(found.holding.is_empty() && !found.not_read);
    let found = history.findings(t0 + secs(3), &t);
    assert!(found.not_read);
    assert_eq!(found.holding, vec![Kind::NotReadWhileStreaming]);

    // Idle and then not read: nothing to say about streaming.
    let mut idle = History::default();
    idle.record(t0, &Livestream { status: UnitStatus::Idle, bitrate: 0, duration: None, cache: Some(0) }, &t);
    let found = idle.findings(t0 + secs(5), &t);
    assert!(found.not_read && found.holding.is_empty());
}

#[test]
fn old_cache_numbers_are_not_judged_once_not_read() {
    let t = Thresholds::default();
    let t0 = Instant::now();
    let mut history = History::default();
    history.record(t0, &streaming(95), &t);
    assert!(holds(&history.findings(t0, &t), Kind::CacheVeryHigh));
    assert!(!holds(&history.findings(t0 + secs(3), &t), Kind::CacheVeryHigh));
}

#[test]
fn no_cache_notice_while_idle() {
    let t0 = Instant::now();
    let idle = |cache| Livestream { status: UnitStatus::Idle, bitrate: 0, duration: None, cache: Some(cache) };
    let readings: Vec<Livestream> = (0..=12).map(|i| idle(30 + i * 5)).collect();
    let (_, found, _) = feed(t0, &readings);
    assert!(found.holding.is_empty(), "{:?}", found.holding);
    assert!(!found.cache_not_returned);
}

#[test]
fn no_cache_notice_when_the_unit_does_not_return_cache() {
    let t0 = Instant::now();
    let (_, found, _) = feed(t0, &[Livestream { cache: None, ..streaming(0) }]);
    assert!(found.holding.is_empty());
    assert!(found.cache_not_returned);
}

#[test]
fn thresholds_are_settings() {
    let t = Thresholds { now_level: 50, ..Thresholds::default() };
    let t0 = Instant::now();
    let mut history = History::default();
    history.record(t0, &streaming(50), &t);
    assert!(holds(&history.findings(t0, &t), Kind::CacheVeryHigh));
}

// 6. Over: clear for 30 seconds. And "acknowledged".

fn findings(holding: &[Kind]) -> Findings {
    Findings { holding: holding.to_vec(), ..Findings::default() }
}

#[test]
fn raised_once_and_over_after_thirty_seconds_clear() {
    let t = Thresholds::default();
    let t0 = Instant::now();
    let mut events = Events::default();
    assert_eq!(events.update(t0, &findings(&[Kind::CacheRose]), &t), vec![Change::Raised(Kind::CacheRose)]);
    assert_eq!(events.update(t0 + secs(1), &findings(&[Kind::CacheRose]), &t), vec![]);
    // Clear from 2 s.
    assert_eq!(events.update(t0 + secs(2), &findings(&[]), &t), vec![]);
    assert_eq!(events.update(t0 + secs(31), &findings(&[]), &t), vec![], "29 s clear: still on");
    assert_eq!(events.level(), Some(Level::LookAtThis));
    assert_eq!(events.update(t0 + secs(32), &findings(&[]), &t), vec![Change::Recovered(Kind::CacheRose)]);
    assert_eq!(events.level(), None);
}

#[test]
fn coming_back_before_it_is_over_is_the_same_event() {
    let t = Thresholds::default();
    let t0 = Instant::now();
    let mut events = Events::default();
    events.update(t0, &findings(&[Kind::CacheStayedHigh]), &t);
    events.update(t0 + secs(1), &findings(&[]), &t);
    // Back after 20 s clear: not raised again, and the 30 s start over.
    assert_eq!(events.update(t0 + secs(21), &findings(&[Kind::CacheStayedHigh]), &t), vec![]);
    events.update(t0 + secs(22), &findings(&[]), &t);
    assert_eq!(events.update(t0 + secs(51), &findings(&[]), &t), vec![]);
    assert_eq!(events.update(t0 + secs(52), &findings(&[]), &t), vec![Change::Recovered(Kind::CacheStayedHigh)]);
    // After it is over, a new occurrence is a new event.
    assert_eq!(
        events.update(t0 + secs(53), &findings(&[Kind::CacheStayedHigh]), &t),
        vec![Change::Raised(Kind::CacheStayedHigh)]
    );
}

#[test]
fn acknowledged_keeps_the_mark_until_it_is_over() {
    let t = Thresholds::default();
    let t0 = Instant::now();
    let mut events = Events::default();
    events.update(t0, &findings(&[Kind::CacheVeryHigh, Kind::CacheRose]), &t);
    events.acknowledge(Kind::CacheVeryHigh);
    let on = events.on();
    assert_eq!(on.len(), 2);
    assert!(on.iter().any(|e| e.kind == Kind::CacheVeryHigh && e.acknowledged));
    assert!(on.iter().any(|e| e.kind == Kind::CacheRose && !e.acknowledged));
    assert_eq!(events.level(), Some(Level::RightNow), "acknowledged, but still on");
    // Still the same event while it holds: nothing raised again.
    assert_eq!(events.update(t0 + secs(5), &findings(&[Kind::CacheVeryHigh]), &t), vec![]);
}

#[test]
fn time_not_read_does_not_count_towards_over() {
    let t = Thresholds::default();
    let t0 = Instant::now();
    let mut events = Events::default();
    events.update(t0, &findings(&[Kind::CacheVeryHigh]), &t);
    let not_read = Findings { holding: vec![Kind::NotReadWhileStreaming], not_read: true, ..Findings::default() };
    // Not read for 40 s: the cache could not be checked, so it is not over.
    for s in 1..=40 {
        events.update(t0 + secs(s), &not_read, &t);
    }
    assert!(events.on().iter().any(|e| e.kind == Kind::CacheVeryHigh));
    // Read again, clear: over 30 s later. "Not read while streaming" ends the same way.
    events.update(t0 + secs(41), &findings(&[]), &t);
    let changes = events.update(t0 + secs(71), &findings(&[]), &t);
    assert!(changes.contains(&Change::Recovered(Kind::CacheVeryHigh)));
    assert!(changes.contains(&Change::Recovered(Kind::NotReadWhileStreaming)));
}
