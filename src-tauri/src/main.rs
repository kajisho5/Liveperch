// The window around the core. Every decision lives in `liveperch-core`, and every request to a
// unit in `liveperch-client`. The window itself is given no permission to reach the network
// (capabilities/default.json and the content security policy in tauri.conf.json): it only gets
// what the app sends it.

// In a release build the app is a Windows GUI program, so Windows never opens a console window
// (a command prompt) for it. The build in GitHub Actions checks this in the .exe itself.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use liveperch_client::{watch, Http, Update};
use liveperch_core::alert::Thresholds;
use liveperch_core::monitor::Monitor;
use liveperch_core::{record, unit};
use serde::Serialize;
use std::sync::Mutex;
use std::time::SystemTime;
use tauri::{AppHandle, Emitter, Manager};

/// One unit's update, as the window gets it (event `unit-update`).
#[derive(Clone, Serialize)]
struct UnitUpdate {
    /// The unit's place in the list of registered units.
    index: usize,
    #[serde(flatten)]
    update: Update,
}

/// What went wrong while starting, for the window to show (command `start_problems`).
#[derive(Default)]
struct StartProblems(Mutex<Vec<String>>);

#[tauri::command]
fn start_problems(problems: tauri::State<'_, StartProblems>) -> Vec<String> {
    problems.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A registered unit, as the window shows it. The index of an update is its place here.
#[derive(Clone, Serialize)]
struct UnitShown {
    name: String,
    address: String,
    destination_note: String,
}

/// The registered units, as read at the start (command `units`).
#[derive(Default)]
struct Registered(Mutex<Vec<UnitShown>>);

#[tauri::command]
fn units(registered: tauri::State<'_, Registered>) -> Vec<UnitShown> {
    registered.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn main() {
    let result = tauri::Builder::default()
        .manage(StartProblems::default())
        .manage(Registered::default())
        .invoke_handler(tauri::generate_handler![start_problems, units])
        .setup(|app| {
            let problems = start_watching(app.handle())?;
            *app.state::<StartProblems>().0.lock().unwrap_or_else(|e| e.into_inner()) = problems;
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("Liveperch could not start: {e}");
        std::process::exit(1);
    }
}

/// Reads the registered units and starts reading each one every second. Problems that leave
/// the app usable are returned for the window; a folder that cannot be made stops the start.
fn start_watching(app: &AppHandle) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut problems = Vec::new();
    let data = app.path().app_data_dir()?;
    let records = data.join("records");
    std::fs::create_dir_all(&records)?;
    if let Err(e) = record::remove_old(&records, record::KEEP_DEFAULT, SystemTime::now()) {
        problems.push(format!("old records could not be removed: {e}"));
    }
    let units = match unit::load(&data.join("units.json")) {
        Ok(units) => units,
        Err(e) => {
            // The file is left as it is, and nothing is read until it is fixed.
            problems.push(e.to_string());
            return Ok(problems);
        }
    };

    *app.state::<Registered>().0.lock().unwrap_or_else(|e| e.into_inner()) = units
        .list()
        .iter()
        .map(|u| UnitShown { name: u.name.clone(), address: u.address.to_string(), destination_note: u.destination_note.clone() })
        .collect();

    let http = Http::new()?;
    for (index, unit) in units.list().iter().enumerate() {
        let monitor = Monitor::new(&unit.name, &unit.address.to_string(), Thresholds::default());
        let app = app.clone();
        let on_update = move |update: Update| {
            // Fails only when the window is gone; the next second tries again.
            let _ = app.emit("unit-update", UnitUpdate { index, update });
        };
        // Each unit has its own task, so one unit not replying never holds up another.
        tauri::async_runtime::spawn(watch(http.clone(), unit.address.urls(), monitor, records.clone(), on_update));
    }
    Ok(problems)
}
