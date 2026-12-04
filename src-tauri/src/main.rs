// The window around the core. Every decision lives in `liveperch-core`, and every request to a
// unit in `liveperch-client`. The window itself is given no permission to reach the network
// (capabilities/default.json and the content security policy in tauri.conf.json): it only gets
// what the app sends it.

// In a release build the app is a Windows GUI program, so Windows never opens a console window
// (a command prompt) for it. The build in GitHub Actions checks this in the .exe itself.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use liveperch_client::{try_unit, watch, Http, UnitName, Update};
use liveperch_core::alert::Thresholds;
use liveperch_core::monitor::Monitor;
use liveperch_core::trial::Trial;
use liveperch_core::unit::{self, AddressRefusal, RegisterRefusal, Unit, UnitAddress, Units, MAX_UNITS};
use liveperch_core::record;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};

/// One unit's update, as the window gets it (event `unit-update`).
#[derive(Clone, Serialize)]
struct UnitUpdate {
    /// The unit's id in [`UnitsShown`]. Ids stay the same while the app runs.
    id: u64,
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

/// A registered unit, as the window shows it.
#[derive(Clone, Serialize)]
struct UnitShown {
    id: u64,
    name: String,
    address: String,
    destination_note: String,
}

/// The registered units, in the order of the list (command `units`).
#[derive(Serialize)]
struct UnitsShown {
    units: Vec<UnitShown>,
    /// How many can be registered.
    max: usize,
    /// No more can be added.
    full: bool,
    /// False when the file of units could not be read at the start: it is then left as it is,
    /// and nothing can be changed until it is fixed.
    can_change: bool,
}

/// Why a change on the units screen was not made.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Refused {
    Address { refusal: AddressRefusal },
    Register { refusal: RegisterRefusal },
    /// The file of units could not be read at the start, so Liveperch does not write over it.
    FileNotRead,
    /// The change could not be saved, so it was not made.
    NotSaved { detail: String },
    /// No unit has this id (it was removed).
    Gone,
}

/// One registered unit while the app runs.
struct Entry {
    id: u64,
    name: UnitName,
    reading: JoinHandle<()>,
}

/// The registered units, and the reading of each.
struct Registry {
    /// `None` when the file could not be read at the start.
    units: Option<Units>,
    /// One for each unit, in the same order.
    entries: Vec<Entry>,
    next_id: u64,
    file: PathBuf,
    records: PathBuf,
    http: Http,
    app: AppHandle,
}

struct Shared(Mutex<Registry>);

fn lock(shared: &Shared) -> MutexGuard<'_, Registry> {
    shared.0.lock().unwrap_or_else(|e| e.into_inner())
}

impl Registry {
    fn shown(&self) -> UnitsShown {
        let list = self.units.as_ref().map(|u| u.list()).unwrap_or_default();
        UnitsShown {
            units: list
                .iter()
                .zip(&self.entries)
                .map(|(u, e)| UnitShown {
                    id: e.id,
                    name: u.name.clone(),
                    address: u.address.to_string(),
                    destination_note: u.destination_note.clone(),
                })
                .collect(),
            max: MAX_UNITS,
            full: self.units.as_ref().is_none_or(Units::is_full),
            can_change: self.units.is_some(),
        }
    }

    fn index(&self, id: u64) -> Result<usize, Refused> {
        self.entries.iter().position(|e| e.id == id).ok_or(Refused::Gone)
    }

    /// Starts reading one unit every second, under a new id.
    fn start_reading(&mut self, unit: &Unit) -> Entry {
        let id = self.next_id;
        self.next_id += 1;
        let name = UnitName::new(&unit.name);
        let monitor = Monitor::new(&unit.name, &unit.address.to_string(), Thresholds::default());
        let app = self.app.clone();
        let on_update = move |update: Update| {
            // Fails only when the window is gone; the next second tries again.
            let _ = app.emit("unit-update", UnitUpdate { id, update });
        };
        // Each unit has its own task, so one unit not replying never holds up another.
        let reading =
            tauri::async_runtime::spawn(watch(self.http.clone(), unit.address.urls(), name.clone(), monitor, self.records.clone(), on_update));
        Entry { id, name, reading }
    }

    /// Makes a change to a copy of the units, saves it, and only then keeps it.
    fn change(&mut self, make: impl FnOnce(&mut Units) -> Result<(), Refused>) -> Result<(), Refused> {
        let mut units = self.units.clone().ok_or(Refused::FileNotRead)?;
        make(&mut units)?;
        unit::save(&self.file, &units).map_err(|e| Refused::NotSaved { detail: e.to_string() })?;
        self.units = Some(units);
        Ok(())
    }
}

fn address(text: &str) -> Result<UnitAddress, Refused> {
    UnitAddress::parse(text).map_err(|refusal| Refused::Address { refusal })
}

#[tauri::command]
fn units(shared: tauri::State<'_, Shared>) -> UnitsShown {
    lock(&shared).shown()
}

/// Registers a unit and starts reading it. Returns its id.
#[tauri::command]
fn add_unit(name: String, address_text: String, destination_note: String, shared: tauri::State<'_, Shared>) -> Result<u64, Refused> {
    let mut registry = lock(&shared);
    let unit = Unit { name, address: address(&address_text)?, destination_note };
    let added = unit.clone();
    registry.change(|units| units.add(unit).map_err(|refusal| Refused::Register { refusal }))?;
    let entry = registry.start_reading(&added);
    let id = entry.id;
    registry.entries.push(entry);
    Ok(id)
}

/// Changes a unit. A new address starts its reading afresh; a new name or note does not.
#[tauri::command]
fn change_unit(
    id: u64,
    name: String,
    address_text: String,
    destination_note: String,
    shared: tauri::State<'_, Shared>,
) -> Result<(), Refused> {
    let mut registry = lock(&shared);
    let index = registry.index(id)?;
    let unit = Unit { name, address: address(&address_text)?, destination_note };
    let was = registry.units.as_ref().ok_or(Refused::FileNotRead)?.list()[index].address;
    let changed = unit.clone();
    registry.change(|units| match units.replace(index, unit) {
        Some(result) => result.map_err(|refusal| Refused::Register { refusal }),
        None => Err(Refused::Gone),
    })?;
    if changed.address == was {
        registry.entries[index].name.set(&changed.name);
    } else {
        registry.entries[index].reading.abort();
        let entry = registry.start_reading(&changed);
        registry.entries[index] = entry;
    }
    Ok(())
}

/// Removes a unit and stops reading it.
#[tauri::command]
fn remove_unit(id: u64, shared: tauri::State<'_, Shared>) -> Result<(), Refused> {
    let mut registry = lock(&shared);
    let index = registry.index(id)?;
    registry.change(|units| units.remove(index).map(drop).ok_or(Refused::Gone))?;
    registry.entries.remove(index).reading.abort();
    Ok(())
}

/// "Test": asks the unit for its product and its stream state, and says how far it got.
#[tauri::command]
async fn test_unit(id: u64, shared: tauri::State<'_, Shared>) -> Result<Trial, Refused> {
    let (http, urls) = {
        let registry = lock(&shared);
        let index = registry.index(id)?;
        let units = registry.units.as_ref().ok_or(Refused::FileNotRead)?;
        (registry.http.clone(), units.list()[index].address.urls())
    };
    Ok(try_unit(&http, &urls).await)
}

fn main() {
    let result = tauri::Builder::default()
        .manage(StartProblems::default())
        .invoke_handler(tauri::generate_handler![start_problems, units, add_unit, change_unit, remove_unit, test_unit])
        .setup(|app| {
            let (registry, problems) = start_watching(app.handle())?;
            app.manage(Shared(Mutex::new(registry)));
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
fn start_watching(app: &AppHandle) -> Result<(Registry, Vec<String>), Box<dyn std::error::Error>> {
    let mut problems = Vec::new();
    let data = app.path().app_data_dir()?;
    let records = data.join("records");
    std::fs::create_dir_all(&records)?;
    if let Err(e) = record::remove_old(&records, record::KEEP_DEFAULT, SystemTime::now()) {
        problems.push(format!("old records could not be removed: {e}"));
    }
    let file = data.join("units.json");
    let units = match unit::load(&file) {
        Ok(units) => Some(units),
        Err(e) => {
            // The file is left as it is, and nothing is read or changed until it is fixed.
            problems.push(e.to_string());
            None
        }
    };
    let mut registry = Registry { units: None, entries: Vec::new(), next_id: 1, file, records, http: Http::new()?, app: app.clone() };
    for unit in units.iter().flat_map(Units::list) {
        let entry = registry.start_reading(unit);
        registry.entries.push(entry);
    }
    registry.units = units;
    Ok((registry, problems))
}
