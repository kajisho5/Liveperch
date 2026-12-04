//! The decisions about updates, as rules that can be tested (issue #19, docs/design.ja.md 14.10,
//! the same rules as kajisho5/Livecanary's `update.rs`, its chapter 22): when Liveperch may ask
//! GitHub whether a newer version is out, and what it then tells the person.
//!
//! Liveperch only tells the person that a version is out and shows its release page. It never
//! downloads or installs anything. Nothing here connects; the only file it writes is
//! `updates.json` in Liveperch's own folder. The app calls it from `src-tauri/src/updates.rs`.

use crate::reading::UnitStatus;
use crate::record::WallTime;
use crate::release::Looked;
use crate::store::{self, FileState, Loaded, Unreadable};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The least time between two looks on Liveperch's own, in milliseconds (24 hours).
pub const LOOK_EVERY_MS: u64 = 24 * 60 * 60 * 1000;

/// Whether the person has allowed looking for new versions. Until they are asked and say yes,
/// Liveperch never asks GitHub.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    #[default]
    NotAsked,
    Allowed,
    Off,
}

/// Whether any registered unit may be streaming (14.3).
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OnAir {
    /// A unit is read and reports a word other than Idle (Connecting, Streaming, Flushing,
    /// Interrupted, or a word the official document does not list).
    Yes,
    /// No unit is registered, or every unit is read and reports Idle.
    No,
    /// A unit is not read now. Never taken as "not streaming".
    NotKnown,
}

/// Whether the registered units may be streaming, from what was read now: one entry per
/// registered unit, `None` for a unit not read now.
pub fn on_air(units: &[Option<&UnitStatus>]) -> OnAir {
    if units.iter().flatten().any(|s| **s != UnitStatus::Idle) {
        OnAir::Yes
    } else if units.iter().any(Option::is_none) {
        OnAir::NotKnown
    } else {
        OnAir::No
    }
}

/// Why Liveperch does not ask now.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    NotAllowed,
    OnAir,
    OnAirNotKnown,
    /// The settings in use came from the copy (`settings.json.good`), so the person's last
    /// choice is not known for sure.
    SettingsFromCopy,
    TooSoon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Go,
    Wait(Why),
}

#[derive(Clone, Copy, Debug)]
pub struct LookInputs {
    pub consent: Consent,
    pub on_air: OnAir,
    pub settings_from_copy: bool,
    /// When Liveperch last asked, whatever the answer was.
    pub last_looked: Option<WallTime>,
    pub now: WallTime,
}

fn may_connect(inputs: &LookInputs) -> Look {
    if inputs.consent != Consent::Allowed {
        return Look::Wait(Why::NotAllowed);
    }
    if inputs.settings_from_copy {
        return Look::Wait(Why::SettingsFromCopy);
    }
    match inputs.on_air {
        OnAir::Yes => Look::Wait(Why::OnAir),
        OnAir::NotKnown => Look::Wait(Why::OnAirNotKnown),
        OnAir::No => Look::Go,
    }
}

/// Whether Liveperch may ask on its own, now.
pub fn may_look(inputs: &LookInputs) -> Look {
    // A clock set back counts as "too soon" until a day after the last look.
    let too_soon = inputs.last_looked.is_some_and(|t| inputs.now.0 < t.0.saturating_add(LOOK_EVERY_MS));
    match may_connect(inputs) {
        Look::Go if too_soon => Look::Wait(Why::TooSoon),
        other => other,
    }
}

/// Whether Liveperch may ask because the person pressed "Look now": the same as on its own,
/// except that the time since the last look does not matter.
pub fn may_look_now(inputs: &LookInputs) -> Look {
    may_connect(inputs)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    /// Nothing to tell.
    None,
    /// A newer version with the same major version.
    Newer(Version),
    /// A newer major version: the person is asked to read the release notes before installing.
    MajorNewer(Version),
}

/// What to tell when the newest published version is `latest`. A test version (pre-release) is
/// never offered.
pub fn offer(current: &Version, latest: &Version) -> Offer {
    if latest <= current || !latest.pre.is_empty() {
        Offer::None
    } else if latest.major > current.major {
        Offer::MajorNewer(latest.clone())
    } else {
        Offer::Newer(latest.clone())
    }
}

/// The file, `updates.json` in Liveperch's own folder, that keeps the person's choice and the
/// last question. Kept apart from `settings.json`, so that an older Liveperch still reads its
/// settings.
pub const FILE_NAME: &str = "updates.json";
/// The version of the file's shape. A file with any other number is not read.
pub const FILE_FORMAT: u32 = 1;

/// The person's choice, and the last question to GitHub.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Updates {
    pub consent: Consent,
    pub last: Option<Looked>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdatesFile {
    format: u32,
    consent: Consent,
    last: Option<Looked>,
}

fn read(text: &str) -> Result<Updates, Unreadable> {
    #[derive(Deserialize)]
    struct FormatOnly {
        format: u32,
    }
    let format = serde_json::from_str::<FormatOnly>(text).map_err(|e| Unreadable::Bad(format!("the file of updates is not in a shape Liveperch knows: {e}")))?.format;
    if format > FILE_FORMAT {
        return Err(Unreadable::Newer(format));
    }
    if format != FILE_FORMAT {
        return Err(Unreadable::Bad(format!("the file of updates has format {format}; this version reads format {FILE_FORMAT}")));
    }
    let file: UpdatesFile = serde_json::from_str(text).map_err(|e| Unreadable::Bad(format!("the file of updates is not in a shape Liveperch knows: {e}")))?;
    Ok(Updates { consent: file.consent, last: file.last })
}

/// Whether the value came from the copy (`updates.json.good`), so that the person's last choice
/// is not known for sure (Livecanary 20.15: "the settings are not the copy").
pub fn from_copy(state: &FileState) -> bool {
    matches!(state, FileState::UsedCopy { .. } | FileState::Newer { used_copy: true, .. })
}

/// Reads the file. A missing file gives no value: the app then starts from [`Updates::default`]
/// (not asked, never looked). A file that cannot be read is set aside and the last good copy is
/// used (`store`); `state` says what happened.
///
/// The copy may hold an older choice (the person may have turned looking off after it was
/// taken). `store` puts the copy back in place for the next start, so the choice is saved there
/// as "not asked": the next start then does not ask either, until the person chooses again. For
/// this run, [`from_copy`] stops every question.
pub fn load(path: &Path) -> Loaded<Updates> {
    let loaded = store::load(path, read);
    if let (Some(value), true) = (&loaded.value, from_copy(&loaded.state)) {
        // Fails only when the file cannot be written; it is then left as it is, and the next
        // start finds the same trouble and does not ask either.
        let _ = save(path, &Updates { consent: Consent::NotAsked, last: value.last.clone() });
    }
    loaded
}

pub fn to_json(updates: &Updates) -> String {
    let file = UpdatesFile { format: FILE_FORMAT, consent: updates.consent, last: updates.last.clone() };
    serde_json::to_string_pretty(&file).expect("the file of updates is plain values")
}

/// Saves the file: written next to it first, then moved over it. The file it replaces is kept as
/// the copy (`store`).
pub fn save(path: &Path, updates: &Updates) -> Result<(), String> {
    store::save(path, &to_json(updates), read)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: WallTime = WallTime(1_796_344_860_000);
    const HOUR: u64 = 60 * 60 * 1000;

    fn inputs() -> LookInputs {
        LookInputs { consent: Consent::Allowed, on_air: OnAir::No, settings_from_copy: false, last_looked: None, now: NOW }
    }

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn nothing_is_asked_until_the_person_has_allowed_it() {
        assert_eq!(Consent::default(), Consent::NotAsked);
        for consent in [Consent::NotAsked, Consent::Off] {
            let i = LookInputs { consent, ..inputs() };
            assert_eq!(may_look(&i), Look::Wait(Why::NotAllowed));
            assert_eq!(may_look_now(&i), Look::Wait(Why::NotAllowed));
        }
        assert_eq!(may_look(&inputs()), Look::Go);
    }

    #[test]
    fn never_while_a_unit_may_stream_and_never_when_that_is_not_known() {
        for on_air in [OnAir::Yes, OnAir::NotKnown] {
            let i = LookInputs { on_air, ..inputs() };
            let why = if on_air == OnAir::Yes { Why::OnAir } else { Why::OnAirNotKnown };
            assert_eq!(may_look(&i), Look::Wait(why));
            assert_eq!(may_look_now(&i), Look::Wait(why), "the button waits too");
        }
    }

    #[test]
    fn not_while_the_settings_come_from_the_copy() {
        assert_eq!(may_look(&LookInputs { settings_from_copy: true, ..inputs() }), Look::Wait(Why::SettingsFromCopy));
    }

    #[test]
    fn once_a_day_on_its_own_but_the_button_does_not_wait() {
        let recent = LookInputs { last_looked: Some(WallTime(NOW.0 - 23 * HOUR)), ..inputs() };
        assert_eq!(may_look(&recent), Look::Wait(Why::TooSoon));
        assert_eq!(may_look_now(&recent), Look::Go);
        assert_eq!(may_look(&LookInputs { last_looked: Some(WallTime(NOW.0 - 24 * HOUR)), ..inputs() }), Look::Go);
        let clock_set_back = LookInputs { last_looked: Some(WallTime(NOW.0 + HOUR)), ..inputs() };
        assert_eq!(may_look(&clock_set_back), Look::Wait(Why::TooSoon));
    }

    #[test]
    fn the_units_say_whether_a_stream_may_be_on() {
        let idle = UnitStatus::Idle;
        let streaming = UnitStatus::Streaming;
        let unknown_word = UnitStatus::from_word("Starting");
        assert_eq!(on_air(&[]), OnAir::No, "no unit registered");
        assert_eq!(on_air(&[Some(&idle), Some(&idle)]), OnAir::No);
        assert_eq!(on_air(&[Some(&idle), None]), OnAir::NotKnown, "a unit not read is not taken as Idle");
        assert_eq!(on_air(&[None, Some(&streaming)]), OnAir::Yes);
        assert_eq!(on_air(&[Some(&unknown_word)]), OnAir::Yes, "a word not in the document is not Idle");
        for word in ["Connecting", "Flushing", "Interrupted"] {
            assert_eq!(on_air(&[Some(&UnitStatus::from_word(word))]), OnAir::Yes, "{word}");
        }
    }

    #[test]
    fn the_file_keeps_the_choice_and_the_last_question() {
        use crate::release::Found;
        let dir = std::env::temp_dir().join(format!("liveperch-updates-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE_NAME);
        let start = load(&path);
        assert_eq!((start.value, start.state), (None, store::FileState::Missing), "no file: the app starts from the default");
        assert_eq!(Updates::default(), Updates { consent: Consent::NotAsked, last: None });
        let updates = Updates { consent: Consent::Allowed, last: Some(Looked { at: NOW, found: Found::NonePublished }) };
        save(&path, &updates).unwrap();
        assert_eq!(load(&path).value, Some(updates));
        assert!(read(r#"{"format":2,"consent":"allowed","last":null}"#).is_err_and(|e| matches!(e, Unreadable::Newer(2))));

        // Damaged: this run uses the copy and asks nothing; the next start does not ask either.
        save(&path, &Updates { consent: Consent::Off, last: None }).unwrap();
        std::fs::write(&path, "not json").unwrap();
        let damaged = load(&path);
        assert_eq!(damaged.value.map(|u| u.consent), Some(Consent::Allowed), "the copy holds the older choice");
        assert!(from_copy(&damaged.state));
        let next = load(&path);
        assert_eq!(next.state, store::FileState::Ok);
        assert_eq!(next.value.map(|u| u.consent), Some(Consent::NotAsked), "the next start asks the person again");
        assert!(read(r#"{"format":1,"consent":"maybe","last":null}"#).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_a_newer_version_is_offered() {
        assert_eq!(offer(&v("0.3.0"), &v("0.3.0")), Offer::None);
        assert_eq!(offer(&v("0.3.0"), &v("0.2.0")), Offer::None);
        assert_eq!(offer(&v("0.3.0"), &v("0.4.0")), Offer::Newer(v("0.4.0")));
        assert_eq!(offer(&v("0.3.0"), &v("0.4.0-beta.1")), Offer::None, "never a test version");
    }

    #[test]
    fn a_major_version_is_told_apart() {
        assert_eq!(offer(&v("0.9.3"), &v("1.0.0")), Offer::MajorNewer(v("1.0.0")));
        assert_eq!(offer(&v("1.2.0"), &v("1.3.0")), Offer::Newer(v("1.3.0")));
    }
}
