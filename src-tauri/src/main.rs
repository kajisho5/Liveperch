// The window around the core. It opens one window and does nothing else yet.
// Every decision lives in `liveperch-core`, and every request to a unit in `liveperch-client`.
// The window itself is given no permission to reach the network (capabilities/default.json and
// the content security policy in tauri.conf.json).

// In a release build the app is a Windows GUI program, so Windows never opens a console window
// (a command prompt) for it. The build in GitHub Actions checks this in the .exe itself.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let result = tauri::Builder::default()
        .setup(|app| {
            // EXPERIMENT (removed before merging): skip the large icon when asked.
            #[cfg(windows)]
            if std::env::var_os("LIVEPERCH_EXPERIMENT_NO_LARGE_ICON").is_none() {
                taskbar::show_app_icon(app);
            }
            #[cfg(not(windows))]
            let _ = app;
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("Liveperch could not start: {e}");
        std::process::exit(1);
    }
}

/// The taskbar on Windows shows a window's large icon (ICON_BIG). Tauri gives the window only the
/// small icon for its title bar (tao's `set_window_icon` sets ICON_SMALL; Tauri 2.13 never calls
/// tao's `set_taskbar_icon`). The large icon is the app icon that tauri-build embeds in the .exe
/// (icons/icon.ico).
///
/// Tried on GitHub Actions' windows-latest (2026-12-04), opened the way Explorer opens it: the
/// taskbar showed the app icon only with both this and an icon.ico whose entries below 256 px are
/// BMP. With either one alone it showed Windows' plain window icon
/// (scripts/ico-small-entries-to-bmp.py).
#[cfg(windows)]
mod taskbar {
    use tauri::utils::platform::WINDOWS_APP_ICON_RESOURCE_ID;
    use tauri::Manager;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, LoadImageW, SendMessageW, ICON_BIG, IMAGE_ICON, LR_DEFAULTCOLOR,
        SM_CXICON, SM_CYICON, WM_SETICON,
    };

    pub fn show_app_icon(app: &tauri::App) {
        let Some(window) = app.get_webview_window("main") else {
            eprintln!("Liveperch could not set its taskbar icon: the main window was not found");
            return;
        };
        if let Err(e) = set_large_icon(&window) {
            // The window still works; only the taskbar shows Windows' plain icon.
            eprintln!("Liveperch could not set its taskbar icon: {e}");
        }
    }

    fn set_large_icon(window: &tauri::WebviewWindow) -> Result<(), String> {
        let hwnd = window.hwnd().map_err(|e| e.to_string())?;
        // SAFETY: plain Win32 calls on this process's own module and window. The icon is kept for
        // the life of the process, because the window keeps using it.
        unsafe {
            let module = GetModuleHandleW(PCWSTR::null()).map_err(|e| e.to_string())?;
            let icon = LoadImageW(
                Some(module.into()),
                // MAKEINTRESOURCE(WINDOWS_APP_ICON_RESOURCE_ID)
                PCWSTR(WINDOWS_APP_ICON_RESOURCE_ID as usize as *const u16),
                IMAGE_ICON,
                GetSystemMetrics(SM_CXICON),
                GetSystemMetrics(SM_CYICON),
                LR_DEFAULTCOLOR,
            )
            .map_err(|e| e.to_string())?;
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(icon.0 as isize)),
            );
        }
        Ok(())
    }
}
