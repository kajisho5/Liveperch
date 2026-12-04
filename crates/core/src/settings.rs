//! The person's settings for notices outside the window (issue #14; docs/design.ja.md chapter
//! 7.3): a sound, and a mark in the tray. Both are off until the person turns them on. Liveperch
//! never shows the system's notifications, so there is no setting for them.
//!
//! This module only decides and reads or writes the text. It never plays a sound.

use serde::{Deserialize, Serialize};
use std::fmt;
use crate::store::{self, Loaded, Unreadable};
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

/// Why the text of the file of settings was not read.
#[derive(Debug)]
pub enum LoadError {
    /// Not the shape Liveperch writes.
    Unreadable(String),
    /// Written by another version of the file's shape.
    UnknownFormat(u32),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Unreadable(e) => write!(f, "the file of settings is not in a shape Liveperch knows: {e}"),
            LoadError::UnknownFormat(n) => write!(f, "the file of settings has format {n}; this version reads format {FILE_FORMAT}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Reads the settings. A missing file means the start: everything off. A file that cannot be
/// read is set aside and the last good copy is used (`store`); `state` says what happened.
pub fn load(path: &Path) -> Loaded<Settings> {
    store::load(path, read)
}

fn read(text: &str) -> Result<Settings, Unreadable> {
    from_json(text).map_err(|e| match e {
        LoadError::UnknownFormat(n) if n > FILE_FORMAT => Unreadable::Newer(n),
        e => Unreadable::Bad(e.to_string()),
    })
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

/// Saves the settings: written next to the file first, then moved over it. The file it replaces
/// is kept as the copy (`store`).
pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
    store::save(path, &to_json(settings), read)
}
