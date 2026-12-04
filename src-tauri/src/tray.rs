// The tray mark (issue #14; docs/design.ja.md chapter 7.3): the white mark with the shape of the
// worst unit's mark on it. Shown only when the person turns it on. It has no menu and does
// nothing when clicked: Liveperch never brings its window to the front by itself.
//
// The shape is the core's (`TrayShape::of`). The pictures are made by tools/tray/render.cjs.

use liveperch_core::screen::TrayShape;
use liveperch_core::state::Mark;
use tauri::image::Image;
use tauri::tray::TrayIconBuilder;
use std::sync::Mutex;
use tauri::AppHandle;

const ID: &str = "liveperch";

/// The picture on the tray now, so it is only set when it changes (updates come every second).
static SHOWN: Mutex<Option<(TrayShape, bool)>> = Mutex::new(None);

fn picture(shape: TrayShape, dark_ink: bool) -> &'static [u8] {
    match (shape, dark_ink) {
        (TrayShape::Plain, false) => include_bytes!("../icons/tray/plain-white.png"),
        (TrayShape::NotYet, false) => include_bytes!("../icons/tray/not_yet-white.png"),
        (TrayShape::LookAtThis, false) => include_bytes!("../icons/tray/look_at_this-white.png"),
        (TrayShape::Stopped, false) => include_bytes!("../icons/tray/stopped-white.png"),
        (TrayShape::Plain, true) => include_bytes!("../icons/tray/plain-black.png"),
        (TrayShape::NotYet, true) => include_bytes!("../icons/tray/not_yet-black.png"),
        (TrayShape::LookAtThis, true) => include_bytes!("../icons/tray/look_at_this-black.png"),
        (TrayShape::Stopped, true) => include_bytes!("../icons/tray/stopped-black.png"),
    }
}

/// Shows the mark for these units' marks, or changes it. On failure, says why; the picture is
/// then not counted as shown, so the next call tries again.
pub fn show(app: &AppHandle, marks: &[Mark]) -> Result<(), String> {
    let shape = TrayShape::of(marks.iter().copied());
    // On a Mac the picture is a "template": the system colours it to suit the menu bar, from its
    // shape alone. Elsewhere it is white, or black on a light Windows taskbar.
    let dark_ink = cfg!(target_os = "macos") || taskbar_is_light();
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    if *shown == Some((shape, dark_ink)) && app.tray_by_id(ID).is_some() {
        return Ok(());
    }
    *shown = None;
    let icon = Image::from_bytes(picture(shape, dark_ink)).map_err(|e| e.to_string())?;
    // On other systems "templated" is the same as a plain icon.
    match app.tray_by_id(ID) {
        Some(tray) => tray.set_icon_templated(Some(icon)).map_err(|e| e.to_string())?,
        None => {
            TrayIconBuilder::with_id(ID).icon_templated(icon).tooltip("Liveperch").build(app).map_err(|e| e.to_string())?;
        }
    }
    *shown = Some((shape, dark_ink));
    Ok(())
}

pub fn hide(app: &AppHandle) {
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let _ = app.remove_tray_by_id(ID);
}

/// Windows: the current user's "SystemUsesLightTheme", which colours the taskbar. Read only.
#[cfg(windows)]
fn taskbar_is_light() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_value::<u32, _>("SystemUsesLightTheme"))
        .is_ok_and(|v| v == 1)
}

#[cfg(not(windows))]
fn taskbar_is_light() -> bool {
    false
}
