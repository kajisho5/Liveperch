// The window around the core. Every decision lives in `liveperch-core`, and every request to a
// unit in `liveperch-client`. The window itself is given no permission to reach the network
// (capabilities/default.json and the content security policy in tauri.conf.json): it only gets
// what the app sends it.

// In a release build the app is a Windows GUI program, so Windows never opens a console window
// (a command prompt) for it. The build in GitHub Actions checks this in the .exe itself.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tray;
mod updates;

use liveperch_client::{try_unit, watch, Http, UnitControl, Update};
use liveperch_core::alert::Thresholds;
use liveperch_core::crash::{self, CrashList};
use liveperch_core::export::{self, Lang};
use liveperch_core::history::{self, History};
use liveperch_core::monitor::Monitor;
use liveperch_core::record;
use liveperch_core::selfcheck::{self, SelfCheck};
use liveperch_core::settings::{self, Settings};
use liveperch_core::state::Mark;
use liveperch_core::store::FileState;
use liveperch_core::trial::Trial;
use liveperch_core::unit::{self, AddressRefusal, RegisterRefusal, Unit, UnitAddress, Units, MAX_UNITS};
use serde::Serialize;
use std::collections::HashMap;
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

/// The check made at the start, and Liveperch's own folder (issue #19; docs/design.ja.md 14.9).
#[derive(Default)]
struct Checked(Mutex<Option<(SelfCheck, PathBuf)>>);

/// What the self-check screen shows (command `self_check`).
#[derive(Serialize)]
struct CheckShown {
    check: SelfCheck,
    /// How many of the checked things need a look (the core's count; the window adds the typefaces).
    check_troubles: usize,
    crashes: CrashList,
}

fn checked(app: &AppHandle) -> Result<(SelfCheck, PathBuf), Refused> {
    app.state::<Checked>().0.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or(Refused::NotChecked)
}

#[tauri::command]
fn self_check(app: AppHandle) -> Result<CheckShown, Refused> {
    let (check, data) = checked(&app)?;
    Ok(CheckShown { check_troubles: check.troubles(), check, crashes: crash::list(&data) })
}

/// The person has opened the self-check screen: the crash records there now are seen.
#[tauri::command]
fn crashes_seen(app: AppHandle) -> Result<(), Refused> {
    let (_, data) = checked(&app)?;
    crash::mark_seen(&data).map_err(|detail| Refused::NotSaved { detail })
}

/// "Write to a file": the self-check and the crash records in one text file, at the place the
/// person picks in the system's "Save" window. Nothing is sent anywhere.
#[tauri::command]
async fn save_check_report(lang: Lang, offset_minutes: i32, fonts_missing: Vec<String>, app: AppHandle) -> Result<Option<String>, Refused> {
    let (check, data) = checked(&app)?;
    let text = crash::report_text(&check, &fonts_missing, &crash::list(&data), env!("CARGO_PKG_VERSION"), lang, std::time::SystemTime::now(), offset_minutes);
    save_as(&app, "liveperch-check", "Text", "txt", text)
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
    /// The setting was saved, but the system did not take the tray mark.
    TrayNotShown { detail: String },
    /// No record of this unit yet (it has not streamed since it was registered).
    NoRecord,
    /// The record could not be read.
    RecordNotRead { detail: String },
    /// The self-check has not run (the app is still starting).
    NotChecked,
    /// "Look now" cannot ask now (issue #19): the core's reason.
    NotNow { why: liveperch_core::update::Why },
    /// There is no release page from GitHub's last answer to open.
    NoRelease,
    /// The system did not open the page.
    NotOpened { detail: String },
}

/// One registered unit while the app runs.
struct Entry {
    id: u64,
    control: UnitControl,
    reading: JoinHandle<()>,
}

/// The notices outside the window (issue #14): the person's settings, where they are saved, and
/// the latest mark of each unit for the tray. Off until the file is read and says otherwise.
#[derive(Default)]
struct Outside(Mutex<OutsideState>);

#[derive(Default)]
struct OutsideState {
    settings: Settings,
    file: Option<PathBuf>,
    marks: HashMap<u64, Mark>,
    /// The latest word of each unit, `None` while it is not read (issue #19: whether a unit may
    /// be streaming).
    words: HashMap<u64, Option<String>>,
}

/// The ids of the units being read, once they are set up.
fn unit_ids(app: &AppHandle) -> Option<Vec<u64>> {
    let shared = app.try_state::<Shared>()?;
    let ids = lock(&shared).entries.iter().map(|e| e.id).collect();
    Some(ids)
}

/// The latest word of each unit (`None` while not read). A unit with no update yet is missing.
fn unit_words(app: &AppHandle) -> HashMap<u64, Option<String>> {
    outside(app).words.clone()
}

fn outside(app: &AppHandle) -> MutexGuard<'_, OutsideState> {
    app.state::<Outside>().inner().0.lock().unwrap_or_else(|e| e.into_inner())
}

/// After each update: plays the sound if the person turned it on, and puts the worst mark on the
/// tray if they turned that on.
fn after_update(app: &AppHandle, id: u64, update: &Update) {
    let (sound, tray_on, marks) = {
        let mut state = outside(app);
        state.marks.insert(id, update.snapshot.road.mark);
        state.words.insert(id, update.snapshot.status.clone());
        (state.settings.sound, state.settings.tray, state.marks.values().copied().collect::<Vec<_>>())
    };
    if let (true, Some(level)) = (sound, update.chime) {
        // Fails only when the window is gone.
        let _ = app.emit("chime", level);
    }
    if tray_on {
        // Not shown: the window still shows everything, and the next second tries again. A failure
        // here is shown when the setting is turned on, and at the start.
        let _ = tray::show(app, &marks);
    }
    // Whether a unit may be streaming decides whether "Look now" can be pressed (issue #19).
    updates::units_changed(app);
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
        let control = UnitControl::new(&unit.name);
        let monitor = Monitor::new(&unit.name, &unit.address.to_string(), Thresholds::default());
        let app = self.app.clone();
        let on_update = move |update: Update| {
            after_update(&app, id, &update);
            // Fails only when the window is gone; the next second tries again.
            let _ = app.emit("unit-update", UnitUpdate { id, update });
        };
        // Each unit has its own task, so one unit not replying never holds up another.
        let reading =
            tauri::async_runtime::spawn(watch(self.http.clone(), unit.address.urls(), control.clone(), monitor, self.records.clone(), on_update));
        Entry { id, control, reading }
    }

    /// Makes a change to a copy of the units, saves it, and only then keeps it.
    fn change(&mut self, make: impl FnOnce(&mut Units) -> Result<(), Refused>) -> Result<(), Refused> {
        let mut units = self.units.clone().ok_or(Refused::FileNotRead)?;
        make(&mut units)?;
        unit::save(&self.file, &units).map_err(|detail| Refused::NotSaved { detail })?;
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
        registry.entries[index].control.set_name(&changed.name);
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
    let app = registry.app.clone();
    drop(registry);
    let (tray_on, marks) = {
        let mut state = outside(&app);
        state.marks.remove(&id);
        state.words.remove(&id);
        (state.settings.tray, state.marks.values().copied().collect::<Vec<_>>())
    };
    if tray_on {
        // As in after_update: the next update tries again.
        let _ = tray::show(&app, &marks);
    }
    updates::units_changed(&app);
    Ok(())
}

/// "I have seen this" for one unit. Its reading takes it at its next second.
#[tauri::command]
fn acknowledge(id: u64, shared: tauri::State<'_, Shared>) -> Result<(), Refused> {
    let registry = lock(&shared);
    let index = registry.index(id)?;
    registry.entries[index].control.acknowledge();
    Ok(())
}

/// The notices outside the window, as set (command `settings`).
#[tauri::command]
fn settings(app: AppHandle) -> Settings {
    outside(&app).settings
}

/// Changes the notices outside the window and saves them. Not changed if not saved.
#[tauri::command]
fn set_settings(next: Settings, app: AppHandle) -> Result<(), Refused> {
    let marks = {
        let mut state = outside(&app);
        let file = state.file.clone().ok_or(Refused::NotSaved { detail: "the folder for settings is not known".into() })?;
        settings::save(&file, &next).map_err(|detail| Refused::NotSaved { detail })?;
        state.settings = next;
        state.marks.values().copied().collect::<Vec<_>>()
    };
    if next.tray {
        tray::show(&app, &marks).map_err(|detail| Refused::TrayNotShown { detail })?;
    } else {
        tray::hide(&app);
    }
    Ok(())
}

/// The record file of a unit that started last.
fn latest_record(id: u64, shared: &Shared) -> Result<PathBuf, Refused> {
    let (folder, address) = {
        let registry = lock(shared);
        let index = registry.index(id)?;
        let units = registry.units.as_ref().ok_or(Refused::FileNotRead)?;
        (registry.records.clone(), units.list()[index].address.to_string())
    };
    record::latest_of(&folder, &address)
        .map_err(|e| Refused::RecordNotRead { detail: e.to_string() })?
        .ok_or(Refused::NoRecord)
}

fn read_record(path: &std::path::Path) -> Result<record::Record, Refused> {
    record::read(path).map_err(|e| Refused::RecordNotRead { detail: e.to_string() })
}

/// The record screen: the unit's stream going on, or its last one (issue #15).
#[tauri::command]
async fn record_view(id: u64, shared: tauri::State<'_, Shared>) -> Result<History, Refused> {
    let path = latest_record(id, &shared)?;
    Ok(history::history(&read_record(&path)?))
}

/// "Save as CSV": the person picks the place in the system's "Save" window, and the CSV is
/// written there and nowhere else. `None`: the person closed the window without saving.
#[tauri::command]
async fn save_csv(
    id: u64,
    lang: Lang,
    offset_minutes: i32,
    app: AppHandle,
    shared: tauri::State<'_, Shared>,
) -> Result<Option<String>, Refused> {
    let path = latest_record(id, &shared)?;
    let text = export::csv(&read_record(&path)?, lang, offset_minutes);
    save_as(&app, record_name(&path), "CSV", "csv", text)
}

/// "Save a report" (issue #16): as "Save as CSV", with the report (one HTML file that needs
/// nothing else). It says when it was made, by this PC's clock, and this app's version.
#[tauri::command]
async fn save_report(
    id: u64,
    lang: Lang,
    offset_minutes: i32,
    app: AppHandle,
    shared: tauri::State<'_, Shared>,
) -> Result<Option<String>, Refused> {
    let path = latest_record(id, &shared)?;
    let made_at = record::WallTime::from_system(SystemTime::now());
    let text = export::report(&read_record(&path)?, lang, offset_minutes, made_at, env!("CARGO_PKG_VERSION"));
    save_as(&app, record_name(&path), "HTML", "html", text)
}

fn record_name(path: &std::path::Path) -> &str {
    path.file_stem().and_then(|s| s.to_str()).unwrap_or("liveperch")
}

/// Opens the system's "Save" window, with the file named `name`, and writes `text` to the place the
/// person picks and nowhere else. `None`: the person closed the window without saving.
fn save_as(app: &AppHandle, name: &str, kind: &str, extension: &str, text: String) -> Result<Option<String>, Refused> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file().set_file_name(format!("{name}.{extension}")).add_filter(kind, &[extension]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    // Waits for the person: the commands that call this run off the main thread.
    let Some(chosen) = dialog.blocking_save_file() else { return Ok(None) };
    let chosen = chosen.into_path().map_err(|e| Refused::NotSaved { detail: e.to_string() })?;
    std::fs::write(&chosen, text).map_err(|e| Refused::NotSaved { detail: e.to_string() })?;
    Ok(Some(chosen.display().to_string()))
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
        .plugin(tauri_plugin_dialog::init())
        .manage(StartProblems::default())
        .manage(Outside::default())
        .manage(Checked::default())
        .manage(updates::Updating::default())
        .invoke_handler(tauri::generate_handler![
            start_problems,
            units,
            add_unit,
            change_unit,
            remove_unit,
            test_unit,
            acknowledge,
            settings,
            set_settings,
            record_view,
            save_csv,
            save_report,
            self_check,
            crashes_seen,
            save_check_report,
            updates::update_shown,
            updates::set_update_consent,
            updates::look_now,
            updates::open_release_page
        ])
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
    // From here on, a panic anywhere is written to `crashes` before anything else happens.
    record_panics(data.clone());
    if let Err(e) = crash::remove_old(&data, SystemTime::now()) {
        problems.push(e);
    }
    let records = data.join("records");
    std::fs::create_dir_all(&records)?;
    let old_records_problem = record::remove_old(&records, record::KEEP_DEFAULT, SystemTime::now())
        .err()
        .map(|e| format!("old records could not be removed: {e}"));
    problems.extend(old_records_problem.clone());
    let settings_file = data.join("settings.json");
    // A file that cannot be read is set aside and the last good copy is used (core `store`).
    // With no copy, everything stays off; changing a setting writes a new file.
    let loaded = settings::load(&settings_file);
    problems.extend(loaded.state.problem("settings.json"));
    let settings_check = (&loaded.state).into();
    let loaded = loaded.value.unwrap_or_default();
    {
        let mut state = outside(app);
        state.settings = loaded;
        state.file = Some(settings_file);
    }
    if loaded.tray {
        if let Err(e) = tray::show(app, &[]) {
            problems.push(format!("the tray mark could not be shown: {e}"));
        }
    }
    problems.extend(updates::start(app, &data));
    let file = data.join("units.json");
    // A file that cannot be read is set aside and the last good copy is used (core `store`).
    // With no copy, no unit is registered and new ones can be. Only a file that could not be
    // set aside blocks changes, so that nothing is written over it.
    let loaded = unit::load(&file);
    problems.extend(loaded.state.problem("units.json"));
    let check = SelfCheck {
        checked_at: record::WallTime::from_system(SystemTime::now()),
        units: (&loaded.state).into(),
        settings: settings_check,
        records: selfcheck::can_write(&records),
        old_records_problem,
    };
    *app.state::<Checked>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some((check, data.clone()));
    let units = match (loaded.value, &loaded.state) {
        (Some(units), _) => Some(units),
        (None, FileState::Damaged { kept_as: None, .. } | FileState::Newer { kept_as: None, .. }) => None,
        (None, _) => Some(Units::default()),
    };
    let mut registry = Registry { units: None, entries: Vec::new(), next_id: 1, file, records, http: Http::new()?, app: app.clone() };
    for unit in units.iter().flat_map(Units::list) {
        let entry = registry.start_reading(unit);
        registry.entries.push(entry);
    }
    registry.units = units;
    Ok((registry, problems))
}

/// Writes a crash record when any part of the app panics, then does what Rust would have done.
/// Writing the record never stops anything: if it cannot be written, nothing else changes.
fn record_panics(data: PathBuf) {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "no error text".to_string());
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line()));
        let record = crash::new_record(SystemTime::now(), env!("CARGO_PKG_VERSION"), &message, location, home.as_deref());
        let _ = crash::write(&data, &record);
        previous(info);
    }));
}
