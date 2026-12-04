//! What "Test" on the units screen finds, for the screenshots of issue #13. Not part of the app:
//! it reads the fake unit on 127.0.0.1, which only the core's test-only feature allows.
//!
//! Writes `<out>/trials.json`: the core's judgement of a unit that answers, of a port where
//! nothing listens, of a unit that does not reply, and of a unit without the REST API; and what the core says about each
//! address the screenshots type.
//!
//! ```text
//! cargo run -p liveperch-client --example trials -- <out folder>
//! ```

use liveperch_client::{try_unit, Http};
use liveperch_core::unit::{urls_on_this_pc_for_tests, UnitAddress};
use liveperch_fake_unit::{Change, FakeUnit, Script};
use std::time::Duration;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let out = std::env::args().nth(1).expect("usage: trials <out folder>");
    std::fs::create_dir_all(&out).expect("out folder");
    let http = Http::new().expect("http");
    let streaming = || Script::new().at(Duration::ZERO, Change::Status("Streaming".into())).at(Duration::ZERO, Change::Cache(Some(1)));

    let answers = FakeUnit::start(streaming()).expect("fake unit");
    let read = try_unit(&http, &urls_on_this_pc_for_tests(answers.address().port())).await;

    let old = FakeUnit::start(streaming().at(Duration::ZERO, Change::NoRestApi)).expect("fake unit");
    let no_rest_api = try_unit(&http, &urls_on_this_pc_for_tests(old.address().port())).await;

    let silent = FakeUnit::start(streaming().at(Duration::ZERO, Change::StopReplying)).expect("fake unit");
    let no_reply = try_unit(&http, &urls_on_this_pc_for_tests(silent.address().port())).await;

    // A port that was just free: nothing listens there.
    let port = std::net::TcpListener::bind("127.0.0.1:0").expect("port").local_addr().expect("port").port();
    let not_reached = try_unit(&http, &urls_on_this_pc_for_tests(port)).await;

    let addresses: serde_json::Map<String, serde_json::Value> = ["203.0.113.5", "encoder.local", "192.168.1.20"]
        .into_iter()
        .map(|a| (a.to_owned(), serde_json::to_value(UnitAddress::parse(a).err()).expect("json")))
        .collect();

    let all = serde_json::json!({
        "read": read,
        "no_rest_api": no_rest_api,
        "not_reached": not_reached,
        "no_reply": no_reply,
        "address_refusals": addresses,
    });
    let path = std::path::Path::new(&out).join("trials.json");
    std::fs::write(&path, serde_json::to_string_pretty(&all).expect("json")).expect("write");
    println!("{}", path.display());
}
