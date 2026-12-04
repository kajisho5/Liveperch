//! The person's settings for notices outside the window (issue #14; docs/design.ja.md chapter
//! 7.3): a sound, and a mark in the tray. Both are off until the person turns them on. Liveperch
//! never shows the system's notifications, so there is no setting for them.
//!
//! This module only decides and reads or writes the text. It never plays a sound.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::io;
use std::path::Path;

/// The version of the file's shape. A file with any other number is not read.
pub const FILE_FORMAT: u32 = 1;

/// The settings. [`Default`] is the start: everything off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Play a sound on this PC when a notice is raised.
    pub sound: bool,
    /// Show the mark in the taskbar (the menu bar on a Mac).
    pub tray: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsFile {
    format: u32,
    sound: bool,
    tray: bool,
}

/// Why the file of settings was not read. Everything stays off then.
#[derive(Debug)]
pub enum LoadError {
    Open(io::Error),
    /// Not the shape Liveperch writes.
    Unreadable(String),
    /// Written by another version of the file's shape.
    UnknownFormat(u32),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Open(e) => write!(f, "the file of settings could not be opened: {e}"),
            LoadError::Unreadable(e) => write!(f, "the file of settings is not in a shape Liveperch knows: {e}"),
            LoadError::UnknownFormat(n) => write!(f, "the file of settings has format {n}; this version reads format {FILE_FORMAT}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Reads the settings. A missing file means the start: everything off.
pub fn load(path: &Path) -> Result<Settings, LoadError> {
    match std::fs::read_to_string(path) {
        Ok(text) => from_json(&text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(LoadError::Open(e)),
    }
}

pub fn from_json(text: &str) -> Result<Settings, LoadError> {
    #[derive(Deserialize)]
    struct FormatOnly {
        format: u32,
    }
    let format = serde_json::from_str::<FormatOnly>(text).map_err(|e| LoadError::Unreadable(e.to_string()))?.format;
    if format != FILE_FORMAT {
        return Err(LoadError::UnknownFormat(format));
    }
    let file: SettingsFile = serde_json::from_str(text).map_err(|e| LoadError::Unreadable(e.to_string()))?;
    Ok(Settings { sound: file.sound, tray: file.tray })
}

pub fn to_json(settings: &Settings) -> String {
    let file = SettingsFile { format: FILE_FORMAT, sound: settings.sound, tray: settings.tray };
    serde_json::to_string_pretty(&file).expect("the file of settings is plain values")
}

/// Saves the settings: written next to the file first, then moved over it.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = Path::new(&tmp);
    std::fs::write(tmp, to_json(settings))?;
    std::fs::rename(tmp, path)
}
