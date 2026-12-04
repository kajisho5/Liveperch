// The window around the core. It opens one window and does nothing else yet.
// Every decision lives in `liveperch-core`, and every request to a unit in `liveperch-client`.
// The window itself is given no permission to reach the network (capabilities/default.json and
// the content security policy in tauri.conf.json).

// In a release build the app is a Windows GUI program, so Windows never opens a console window
// (a command prompt) for it. The build in GitHub Actions checks this in the .exe itself.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(e) = tauri::Builder::default().run(tauri::generate_context!()) {
        eprintln!("Liveperch could not start: {e}");
        std::process::exit(1);
    }
}
