// New versions: Liveperch asks GitHub, at most once a day and only when the person allowed it and
// no unit may be streaming, and shows what it found (issue #19, docs/design.ja.md 14.10 and
// 14.11). Every decision is the core's (`update`, `release`); the question is the client's
// (`github`). Nothing is downloaded: the person installs a new version by hand from the release
// page, which Liveperch only opens in their browser.

use liveperch_client::github::ask_latest;
use liveperch_core::record::WallTime;
use liveperch_core::release::{outcome, Found, Looked, Os, Outcome, PAGE_PREFIX};
use liveperch_core::update::{self, may_look, may_look_now, on_air, Consent, Look, LookInputs, OnAir, Updates, Why};
use semver::Version;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter, Manager};

/// How often the app sees whether it may ask on its own. The core allows once a day.
const SEE_EVERY: Duration = Duration::from_secs(60);

pub struct UpdateState {
    updates: Updates,
    file: PathBuf,
    /// The file was read from its copy (`updates.json.good`): Liveperch does not ask until the
    /// person makes the choice again (core `update::Why::SettingsFromCopy`).
    from_copy: bool,
    /// A question is on its way. Set together with the decision to ask, under one lock
    /// ([`claim`]), so that two questions never go out at once.
    asking: bool,
    /// What "Look now" showed last (`None`: it can be pressed), to tell the window when it
    /// changes ([`units_changed`]).
    shown_cannot: Option<Option<Why>>,
    /// The last save failed: what the system said.
    not_saved: Option<String>,
}

#[derive(Default)]
pub struct Updating(Mutex<Option<UpdateState>>);

fn state(app: &AppHandle) -> MutexGuard<'_, Option<UpdateState>> {
    app.state::<Updating>().inner().0.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reads `updates.json`. Returns a problem for the start, if any.
pub fn start(app: &AppHandle, data: &std::path::Path) -> Option<String> {
    let file = data.join(update::FILE_NAME);
    let loaded = update::load(&file);
    let problem = loaded.state.problem(update::FILE_NAME);
    let from_copy = update::from_copy(&loaded.state);
    *state(app) = Some(UpdateState { updates: loaded.value.unwrap_or_default(), file, from_copy, asking: false, shown_cannot: None, not_saved: None });
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            // The first look waits a minute, so the units have been read by then.
            tokio::time::sleep(SEE_EVERY).await;
            if let Look::Go = claim(&app, false) {
                ask(&app).await;
            }
        }
    });
    problem
}

/// What the units say now: whether one may be streaming (core `update::on_air`).
fn on_air_now(app: &AppHandle) -> OnAir {
    // Before the units are set up, nothing is known.
    let Some(ids) = crate::unit_ids(app) else { return OnAir::NotKnown };
    let words = crate::unit_words(app);
    let statuses: Vec<Option<liveperch_core::reading::UnitStatus>> =
        ids.iter().map(|id| words.get(id).cloned().flatten().map(|w| liveperch_core::reading::UnitStatus::from_word(&w))).collect();
    on_air(&statuses.iter().map(Option::as_ref).collect::<Vec<_>>())
}

/// Whether Liveperch may ask now: on its own (`now` false) or because the person pressed
/// "Look now". Only looks; [`claim`] also starts the question.
fn look(app: &AppHandle, now: bool) -> Look {
    let on_air = on_air_now(app);
    let guard = state(app);
    decide(guard.as_ref(), on_air, now)
}

/// The same as [`look`], and when the answer is "go", marks the question as on its way under the
/// same lock, so that a second press or the minute's check cannot start another one.
fn claim(app: &AppHandle, now: bool) -> Look {
    let on_air = on_air_now(app);
    let mut guard = state(app);
    let answer = decide(guard.as_ref(), on_air, now);
    if let (Look::Go, Some(s)) = (answer, guard.as_mut()) {
        s.asking = true;
    }
    answer
}

fn decide(s: Option<&UpdateState>, on_air: OnAir, now: bool) -> Look {
    let Some(s) = s else { return Look::Wait(Why::NotAllowed) };
    if s.asking {
        return Look::Wait(Why::TooSoon);
    }
    let inputs = LookInputs {
        consent: s.updates.consent,
        on_air,
        settings_from_copy: s.from_copy,
        last_looked: s.updates.last.as_ref().map(|l| l.at),
        now: WallTime::from_system(SystemTime::now()),
    };
    if now {
        may_look_now(&inputs)
    } else {
        may_look(&inputs)
    }
}

/// Asks GitHub once, keeps what it found, and tells the window. Called only after [`claim`]
/// answered "go", which marked the question as on its way.
async fn ask(app: &AppHandle) {
    let _ = app.emit("update-changed", ());
    let found = ask_latest(Os::this()).await;
    {
        let mut guard = state(app);
        if let Some(s) = guard.as_mut() {
            s.asking = false;
            // A failed question counts too: the next is a day later (as Livecanary 22.12).
            s.updates.last = Some(Looked { at: WallTime::from_system(SystemTime::now()), found });
            s.not_saved = update::save(&s.file, &s.updates).err();
        }
    }
    let _ = app.emit("update-changed", ());
}

/// What the update screen and the line on the main screen show (command `update_shown`).
#[derive(Serialize)]
pub struct UpdateShown {
    consent: Consent,
    outcome: Outcome,
    last_at: Option<WallTime>,
    /// Why "Look now" cannot be pressed now; `None` when it can.
    cannot_look: Option<Why>,
    asking: bool,
    from_copy: bool,
    not_saved: Option<String>,
    version: String,
    os: Os,
}

fn shown(app: &AppHandle) -> UpdateShown {
    let cannot_look = match look(app, true) {
        Look::Go => None,
        Look::Wait(why) => Some(why),
    };
    let guard = state(app);
    let current = Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo.toml holds a version");
    let (consent, last, asking, from_copy, not_saved) = match guard.as_ref() {
        Some(s) => (s.updates.consent, s.updates.last.clone(), s.asking, s.from_copy, s.not_saved.clone()),
        None => (Consent::NotAsked, None, false, false, None),
    };
    UpdateShown {
        consent,
        outcome: outcome(last.as_ref(), &current),
        last_at: last.map(|l| l.at),
        cannot_look,
        asking,
        from_copy,
        not_saved,
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: Os::this(),
    }
}

#[tauri::command]
pub fn update_shown(app: AppHandle) -> UpdateShown {
    shown(&app)
}

/// "Allow" or "Off". Saved at once; on a failed save the choice is not kept.
#[tauri::command]
pub fn set_update_consent(consent: Consent, app: AppHandle) -> Result<UpdateShown, crate::Refused> {
    {
        let mut guard = state(&app);
        let s = guard.as_mut().ok_or(crate::Refused::NotChecked)?;
        let next = Updates { consent, last: s.updates.last.clone() };
        update::save(&s.file, &next).map_err(|detail| crate::Refused::NotSaved { detail })?;
        s.updates = next;
        // The person has made the choice again: the copy no longer stands in for it.
        s.from_copy = false;
        s.not_saved = None;
    }
    let _ = app.emit("update-changed", ());
    Ok(shown(&app))
}

/// After the units' state changed: tells the window when "Look now" becomes possible or not, so
/// that the button and its reason follow the units (a unit read Idle, a unit started streaming).
pub fn units_changed(app: &AppHandle) {
    let now = match look(app, true) {
        Look::Go => None,
        Look::Wait(why) => Some(why),
    };
    let changed = {
        let mut guard = state(app);
        match guard.as_mut() {
            Some(s) if s.shown_cannot != Some(now) => {
                s.shown_cannot = Some(now);
                true
            }
            _ => false,
        }
    };
    if changed {
        let _ = app.emit("update-changed", ());
    }
}

/// "Look now": asks at once, unless a unit may be streaming or the person has not allowed it.
#[tauri::command]
pub async fn look_now(app: AppHandle) -> Result<UpdateShown, crate::Refused> {
    if let Look::Wait(why) = claim(&app, true) {
        return Err(crate::Refused::NotNow { why });
    }
    ask(&app).await;
    Ok(shown(&app))
}

/// "Open the release page": opens the page GitHub gave in its last answer in the person's
/// browser, only if it is on Liveperch's GitHub. Liveperch sends nothing with it.
#[tauri::command]
pub fn open_release_page(app: AppHandle) -> Result<(), crate::Refused> {
    let page = {
        let guard = state(&app);
        match guard.as_ref().and_then(|s| s.updates.last.as_ref()).map(|l| &l.found) {
            Some(Found::Latest { release }) => release.page.clone(),
            _ => return Err(crate::Refused::NoRelease),
        }
    };
    if !page.starts_with(PAGE_PREFIX) || page.contains(char::is_whitespace) {
        return Err(crate::Refused::NoRelease);
    }
    open_in_browser(&page).map_err(|detail| crate::Refused::NotOpened { detail })
}

/// The system's own way to open a web page (as kajisho5/Livecanary 22.12): `url.dll` on
/// Windows, `open` on macOS. The page is one argument, never read by a shell.
fn open_in_browser(page: &str) -> Result<(), String> {
    let mut command = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else {
        return Err("this system has no way set up to open a page".into());
    };
    command.arg(page).spawn().map(drop).map_err(|e| e.to_string())
}
