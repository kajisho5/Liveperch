//! What is shown for a unit, and when a reading stops counting as current (issue #7).
//! The time is set by the test: nothing here reads the clock.

use liveperch_core::reading::{Livestream, UnitStatus};
use liveperch_core::state::{self, Current, Latest, Line, Mark, What, STALE_AFTER};
use std::time::{Duration, Instant};

fn reading(status: UnitStatus) -> Livestream {
    Livestream { status, bitrate: 4_000_000, duration: Some(10), cache: Some(3) }
}

#[test]
fn nothing_read_yet() {
    let latest = Latest::default();
    assert_eq!(latest.current(Instant::now()), Current::NotRead { last_read_at: None, last_status: None });
}

#[test]
fn a_reading_counts_for_three_seconds_and_no_longer() {
    assert_eq!(STALE_AFTER, Duration::from_secs(3));
    let t0 = Instant::now();
    let mut latest = Latest::default();
    latest.record(t0, reading(UnitStatus::Streaming));

    assert!(matches!(latest.current(t0), Current::Read(_)));
    assert!(matches!(latest.current(t0 + Duration::from_millis(2999)), Current::Read(_)));
    assert_eq!(
        latest.current(t0 + Duration::from_secs(3)),
        Current::NotRead { last_read_at: Some(t0), last_status: Some(&UnitStatus::Streaming) }
    );
    assert!(matches!(latest.current(t0 + Duration::from_secs(60)), Current::NotRead { .. }));
}

#[test]
fn a_new_reading_makes_it_current_again() {
    let t0 = Instant::now();
    let mut latest = Latest::default();
    latest.record(t0, reading(UnitStatus::Streaming));
    let t5 = t0 + Duration::from_secs(5);
    assert!(matches!(latest.current(t5), Current::NotRead { .. }));
    latest.record(t5, reading(UnitStatus::Interrupted));
    assert_eq!(latest.current(t5 + Duration::from_secs(1)), Current::Read(&reading(UnitStatus::Interrupted)));
}

#[test]
fn an_older_reading_does_not_replace_a_newer_one() {
    let t0 = Instant::now();
    let mut latest = Latest::default();
    latest.record(t0 + Duration::from_secs(2), reading(UnitStatus::Interrupted));
    latest.record(t0 + Duration::from_secs(1), reading(UnitStatus::Streaming));
    assert_eq!(latest.current(t0 + Duration::from_secs(2)), Current::Read(&reading(UnitStatus::Interrupted)));
}

#[test]
fn the_table_of_chapter_7_1() {
    let cases = [
        (UnitStatus::Idle, Mark::NotYet, Line::Dotted),
        (UnitStatus::Connecting, Mark::Reconnecting, Line::AmberDashed),
        (UnitStatus::Streaming, Mark::Normal, Line::WhiteSolid),
        (UnitStatus::Flushing, Mark::LookAtThis, Line::AmberDashed),
        (UnitStatus::Interrupted, Mark::Stopped, Line::RedDashed),
    ];
    for (status, mark, line) in cases {
        let r = reading(status.clone());
        let shown = state::shown(Current::Read(&r));
        assert_eq!((shown.mark, shown.line), (mark, line), "{status:?}");
        assert_eq!(shown.what, What::Status(&status));
    }
}

#[test]
fn an_unknown_word_is_shown_as_it_is_and_never_as_normal() {
    let r = reading(UnitStatus::Unknown("Paused".into()));
    let shown = state::shown(Current::Read(&r));
    assert_eq!((shown.mark, shown.line), (Mark::NotYet, Line::Dotted));
    assert_eq!(shown.what, What::Status(&UnitStatus::Unknown("Paused".into())));
}

#[test]
fn not_read_is_not_red_and_says_when_it_was_last_read() {
    let t0 = Instant::now();
    let mut latest = Latest::default();
    latest.record(t0, reading(UnitStatus::Interrupted));
    let shown = state::shown(latest.current(t0 + Duration::from_secs(10)));
    assert_eq!((shown.mark, shown.line), (Mark::NotYet, Line::Dotted));
    assert_eq!(shown.what, What::NotRead { last_read_at: Some(t0) });
}
