//! Reads one record file and writes what the record screen shows (`<out>.json`) and its CSV in
//! English and Japanese (`<out>-en.csv`, `<out>-ja.csv`), for the screenshots of issue #15
//! (tools/screens/README.md). Not part of the app.
//!
//! usage: cargo run -p liveperch-core --example history -- <record.jsonl> <out> [offset minutes]

use liveperch_core::export::{self, Lang};
use liveperch_core::{history, record};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(out)) = (args.next(), args.next()) else {
        return Err("usage: history <record.jsonl> <out> [offset minutes]".into());
    };
    let offset: i32 = args.next().map(|a| a.parse()).transpose()?.unwrap_or(540);
    let record = record::read(input.as_ref())?;
    std::fs::write(format!("{out}.json"), serde_json::to_string(&history::history(&record))?)?;
    std::fs::write(format!("{out}-en.csv"), export::csv(&record, Lang::En, offset))?;
    std::fs::write(format!("{out}-ja.csv"), export::csv(&record, Lang::Ja, offset))?;
    Ok(())
}
