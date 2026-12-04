//! The scenes of the approved mock-ups, played by the fake unit, for the screenshots of the
//! main window (issue #12). Not part of the app: it reads the fake unit on 127.0.0.1, which only
//! the core's test-only feature allows.
//!
//! Every scene runs at the same time, in real time, for [`LENGTH`] (a little over the graph's
//! 10 minutes). The latest update of each is written to `<out>/<scene>.json`, as the window
//! gets it.
//!
//! ```text
//! cargo run -p liveperch-client --example screens -- <out folder>
//! ```

use liveperch_client::{watch, Http, UnitControl, Update};
use liveperch_core::alert::Thresholds;
use liveperch_core::monitor::Monitor;
use liveperch_core::unit::urls_on_this_pc_for_tests;
use liveperch_fake_unit::{Change, FakeUnit, Script};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long every scene runs, in seconds.
const LENGTH: u64 = 615;

struct Scene {
    id: &'static str,
    /// The unit's address as the window writes it: a documentation address, as in the mock-ups.
    /// The fake unit itself listens on 127.0.0.1.
    shown_address: &'static str,
    script: Script,
}

/// A bitrate that moves a little around 6 Mbps, like the mock-ups (not a real unit's numbers).
fn bitrate(s: u64) -> u64 {
    let wobble = ((s * 7919) % 97) as i64 - 48;
    (6_000_000 + wobble * 1_500) as u64
}

/// A scene: at each second `s`, the status, the cache and the duration it returns.
fn play(status: impl Fn(u64) -> &'static str, cache: impl Fn(u64) -> u64, duration_at_end: u64) -> Script {
    let mut script = Script::new();
    let mut last_status = "";
    for s in 0..=LENGTH {
        let at = Duration::from_secs(s);
        let now = status(s);
        if now != last_status {
            script = script.at(at, Change::Status(now.into()));
            last_status = now;
        }
        script = script
            .at(at, Change::Bitrate(bitrate(s)))
            .at(at, Change::Cache(Some(cache(s))))
            .at(at, Change::Duration(Some(duration_at_end - LENGTH + s)));
    }
    script
}

/// A straight rise from `(s0, c0)` to `(s1, c1)`, held outside.
fn ramp(s: u64, s0: u64, c0: f64, s1: u64, c1: f64) -> u64 {
    let k = ((s as f64 - s0 as f64) / (s1 as f64 - s0 as f64)).clamp(0.0, 1.0);
    (c0 + (c1 - c0) * k).round() as u64
}

fn scenes() -> Vec<Scene> {
    let end = LENGTH;
    vec![
        // P1: streaming, the cache does not move.
        Scene { id: "p1-calm", shown_address: "192.0.2.21", script: play(|_| "Streaming", |_| 1, 4080) },
        // P2: the cache starts to fill while the unit still reports Streaming.
        Scene {
            id: "p2-filling",
            shown_address: "192.0.2.21",
            script: play(|_| "Streaming", |s| ramp(s, end - 65, 2.0, end, 25.0), 4266),
        },
        // P3: the cache fills, then the unit reports Interrupted.
        Scene {
            id: "p3-interrupted",
            shown_address: "192.0.2.21",
            script: play(
                |s| if s >= end - 38 { "Interrupted" } else { "Streaming" },
                |s| if s < end - 38 { ramp(s, end - 130, 1.0, end - 38, 26.0) } else { ramp(s, end - 38, 26.0, end, 64.0) },
                4305,
            ),
        },
        // P4: Interrupted, then Flushing while the cache goes down.
        Scene {
            id: "p4-flushing",
            shown_address: "192.0.2.21",
            script: play(
                |s| match s {
                    s if s >= end - 48 => "Flushing",
                    s if s >= end - 90 => "Interrupted",
                    _ => "Streaming",
                },
                |s| match s {
                    s if s >= end - 48 => ramp(s, end - 48, 71.0, end, 12.0),
                    s if s >= end - 90 => ramp(s, end - 90, 24.0, end - 48, 71.0),
                    s => ramp(s, end - 150, 1.0, end - 90, 24.0),
                },
                4360,
            ),
        },
        // Not read while streaming, for 1 min 40 s.
        Scene {
            id: "p8a-not-read",
            shown_address: "192.0.2.21",
            script: play(|_| "Streaming", |_| 1, 4080).at(Duration::from_secs(end - 100), Change::StopReplying),
        },
        // Idle the whole time (no stream): Liveperch's notice about itself may show (issue #19).
        Scene {
            id: "p13-idle",
            shown_address: "192.0.2.21",
            script: Script::new()
                .at(Duration::ZERO, Change::Status("Idle".into()))
                .at(Duration::ZERO, Change::Bitrate(0))
                .at(Duration::ZERO, Change::Cache(Some(0)))
                .at(Duration::ZERO, Change::Duration(None)),
        },
        // Never read.
        Scene {
            id: "p8b-never-read",
            shown_address: "192.0.2.21",
            script: Script::new().at(Duration::ZERO, Change::StopReplying),
        },
        // The worst case: long names, a time not read in the middle, the cache at 100 %.
        Scene {
            id: "worst",
            shown_address: "192.0.2.254",
            script: play(
                |s| if s >= end - 40 { "Interrupted" } else { "Streaming" },
                |s| ramp(s, end - 200, 3.0, end - 60, 100.0),
                35_999,
            )
            .at(Duration::from_secs(end - 400), Change::StopReplying)
            .at(Duration::from_secs(end - 330), Change::Reply),
        },
    ]
}

fn write(out: &Path, id: &str, update: &Update) {
    let json = serde_json::to_string(update).expect("an update is plain JSON");
    let tmp = out.join(format!("{id}.json.tmp"));
    std::fs::write(&tmp, json).and_then(|()| std::fs::rename(&tmp, out.join(format!("{id}.json")))).expect("write the scene");
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("usage: screens <out folder>"));
    std::fs::create_dir_all(&out).expect("make the out folder");

    let mut fakes = Vec::new();
    for scene in scenes() {
        let fake = FakeUnit::start(scene.script).expect("start the fake unit");
        let urls = urls_on_this_pc_for_tests(fake.address().port());
        let monitor = Monitor::new("Main", scene.shown_address, Thresholds::default());
        // Each scene has its own records: they share an address and start in the same second.
        let records = out.join("records").join(scene.id);
        std::fs::create_dir_all(&records).expect("make the records folder");
        let (out, id) = (out.clone(), scene.id);
        tokio::spawn(watch(Http::new().expect("http"), urls, UnitControl::new("Main"), monitor, records, move |u| write(&out, id, &u)));
        fakes.push(fake);
    }
    tokio::time::sleep(Duration::from_secs(LENGTH)).await;
    eprintln!("done: {}", out.display());
}
