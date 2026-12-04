//! The core of Liveperch.
//!
//! Every decision lives here: which units may be read and where (`unit`), how a reply is read
//! (`reading`), what a state means on screen (`state`), when to alert (`alert`), what is kept
//! (`record`), what the main window shows (`screen`), what the record screen shows (`history`), what "Test" on the units screen found (`trial`), the notices outside the window (`settings`), what is written out (`export`), how Liveperch's own files are kept (`store`), the check it makes of itself (`selfcheck`) the records of it stopping unexpectedly (`crash`) and the rules about new versions (`update`, `release`). See
//! docs/design.ja.md, chapter 12.
//!
//! The core never touches the network or the operating system, so all of it can be tested
//! anywhere. The parts arrive one issue at a time (ROADMAP.md, M1).

pub mod alert;
pub mod crash;
pub mod export;
pub mod history;
pub mod monitor;
pub mod reading;
pub mod record;
pub mod release;
pub mod screen;
pub mod selfcheck;
pub mod settings;
pub mod state;
pub mod store;
pub mod trial;
pub mod unit;
pub mod update;
