//! How Liveperch keeps its own files (`units.json`, `settings.json`). Issue #19, docs/design.ja.md
//! chapter 14.7 step 1, in the same form as kajisho5/Livecanary's `store.rs` (its design chapter
//! 20.6 point 2 and 20.14).
//!
//! Writing: the new text goes to another name first, is flushed to the disk, and is then moved
//! into place, so a file is never half-written. Just before that, the file being replaced is
//! copied to `<name>.good` if it can still be read: the last content known to be good.
//!
//! Reading: if the file cannot be read, the copy is used. A damaged file is never deleted; it is
//! moved to `<name>.damaged`, and the copy is put back in its place, so that the next start reads
//! the copy again rather than finding nothing. A file written by a newer Liveperch is moved to
//! `<name>.format-<n>` and is neither read nor overwritten. A name already in use gets `.2`, `.3`
//! and so on, so a file set aside earlier is never replaced. A file that is there but cannot be
//! opened (another program holds it, or it may not be read) is not taken as damaged: it is left
//! where it is, and is not written over.
//!
//! Each file's own module says how its text is read; this module only moves files.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Why the text of a file was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// Written by a newer Liveperch, in this shape number.
    Newer(u32),
    /// Not a file this version can read, and why.
    Bad(String),
}

/// What was found when a file was read. Never hidden: the window is told (see [`FileState::problem`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileState {
    /// Read without a problem.
    Ok,
    /// Nothing has been saved yet.
    Missing,
    /// The file could not be read, so the copy is in use.
    UsedCopy { why: String, kept_as: Option<PathBuf>, copy_saved_at: Option<SystemTime> },
    /// Neither the file nor a copy could be read.
    Damaged { why: String, kept_as: Option<PathBuf> },
    /// Written by a newer Liveperch. `used_copy` says whether an older copy is in use.
    Newer { format: u32, kept_as: Option<PathBuf>, used_copy: bool },
}

impl FileState {
    /// Whether the person should be told.
    pub fn is_trouble(&self) -> bool {
        !matches!(self, FileState::Ok | FileState::Missing)
    }

    /// What to tell the person, if anything. `name` is the file's name, such as `units.json`.
    pub fn problem(&self, name: &str) -> Option<String> {
        let kept = |kept_as: &Option<PathBuf>| match kept_as.as_deref().and_then(Path::file_name) {
            Some(file) => format!("it was kept as {}", file.to_string_lossy()),
            None => "it was left where it is".to_string(),
        };
        match self {
            FileState::Ok | FileState::Missing => None,
            FileState::UsedCopy { why, kept_as, .. } => {
                Some(format!("{name} could not be read ({why}); {}. The last good copy is in use", kept(kept_as)))
            }
            FileState::Damaged { why, kept_as } => {
                Some(format!("{name} could not be read ({why}) and there is no good copy; {}", kept(kept_as)))
            }
            FileState::Newer { format, kept_as, used_copy } => {
                let rest = if *used_copy { "The last good copy is in use" } else { "There is no older copy to use" };
                Some(format!("{name} was written by a newer Liveperch (format {format}); {}. {rest}", kept(kept_as)))
            }
        }
    }
}

/// A file as it was read, and what was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded<T> {
    pub value: Option<T>,
    pub state: FileState,
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

/// The last content known to be good.
pub fn copy_path(path: &Path) -> PathBuf {
    with_suffix(path, ".good")
}

/// Where a damaged file is set aside (before `.2`, `.3` and so on).
pub fn damaged_path(path: &Path) -> PathBuf {
    with_suffix(path, ".damaged")
}

/// Where a file from a newer Liveperch is set aside (before `.2`, `.3` and so on).
pub fn newer_path(path: &Path, format: u32) -> PathBuf {
    with_suffix(path, &format!(".format-{format}"))
}

fn temp_path(path: &Path) -> PathBuf {
    with_suffix(path, ".tmp")
}

/// `name` if nothing is there yet, otherwise `name.2`, `name.3` and so on. Moving onto a file
/// replaces it on Windows, so a file set aside earlier must not be in the way.
fn unused(name: PathBuf) -> PathBuf {
    if !name.exists() {
        return name;
    }
    (2u32..).map(|n| with_suffix(&name, &format!(".{n}"))).find(|candidate| !candidate.exists()).unwrap_or(name)
}

enum Found<T> {
    Value(T),
    Missing,
    /// The file is there but could not be opened, and why. Not taken as damaged.
    Unopenable(String),
    Unreadable(Unreadable),
}

fn read_one<T>(path: &Path, read: &impl Fn(&str) -> Result<T, Unreadable>) -> Found<T> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Found::Missing,
        Err(e) => return Found::Unopenable(format!("it could not be opened: {e}")),
    };
    match read(&text) {
        Ok(value) => Found::Value(value),
        Err(why) => Found::Unreadable(why),
    }
}

/// Reads a file with `read`, falling back to the copy as described at the top.
pub fn load<T>(path: &Path, read: impl Fn(&str) -> Result<T, Unreadable>) -> Loaded<T> {
    let why = match read_one(path, &read) {
        Found::Value(value) => return Loaded { value: Some(value), state: FileState::Ok },
        Found::Missing => return Loaded { value: None, state: FileState::Missing },
        Found::Unopenable(why) => {
            // Possibly only for a moment (another program holds it): it is neither moved nor
            // written over. The copy is used meanwhile, if there is one.
            let copy = copy_path(path);
            return match read_one(&copy, &read) {
                Found::Value(value) => {
                    let copy_saved_at = std::fs::metadata(&copy).and_then(|m| m.modified()).ok();
                    Loaded { value: Some(value), state: FileState::UsedCopy { why, kept_as: None, copy_saved_at } }
                }
                _ => Loaded { value: None, state: FileState::Damaged { why, kept_as: None } },
            };
        }
        Found::Unreadable(why) => why,
    };

    // Move the unreadable file out of the way, under a name that says what it is. If it cannot
    // be moved it stays where it is: the next save then fails and says so, rather than writing
    // over it.
    let aside = unused(match &why {
        Unreadable::Newer(format) => newer_path(path, *format),
        Unreadable::Bad(_) => damaged_path(path),
    });
    let kept_as = std::fs::rename(path, &aside).ok().map(|()| aside);

    let copy = copy_path(path);
    let from_copy = match read_one(&copy, &read) {
        Found::Value(value) => Some(value),
        Found::Missing | Found::Unopenable(_) | Found::Unreadable(_) => None,
    };
    // The copy goes back in the file's place, so that the next start reads it again. Without
    // this, the next start would find no file and begin with nothing. Only when the unreadable
    // file was moved aside: otherwise it is still there and is not written over.
    let put_back = match (&from_copy, &kept_as) {
        (Some(_), Some(_)) => std::fs::read(&copy).map_err(|e| e.to_string()).and_then(|bytes| write_whole(path, &bytes)).err(),
        _ => None,
    };
    let not_put_back = |why: String| match &put_back {
        Some(e) => format!("{why}; the copy could not be put in its place, so the next start may not find it: {e}"),
        None => why,
    };
    let state = match why {
        Unreadable::Newer(format) => FileState::Newer { format, kept_as, used_copy: from_copy.is_some() },
        Unreadable::Bad(why) if from_copy.is_some() => {
            let copy_saved_at = std::fs::metadata(&copy).and_then(|m| m.modified()).ok();
            FileState::UsedCopy { why: not_put_back(why), kept_as, copy_saved_at }
        }
        Unreadable::Bad(why) => FileState::Damaged { why, kept_as },
    };
    Loaded { value: from_copy, state }
}

/// Writes bytes to `path` without ever leaving a half-written file there.
pub fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = temp_path(path);
    let mut file = std::fs::File::create(&tmp).map_err(|e| format!("could not write {name}: {e}"))?;
    file.write_all(bytes).map_err(|e| format!("could not write {name}: {e}"))?;
    file.sync_all().map_err(|e| format!("could not write {name} to the disk: {e}"))?;
    drop(file);
    std::fs::rename(&tmp, path).map_err(|e| format!("could not put {name} in place: {e}"))
}

/// Saves `text` as the file. The content it replaces is first kept as the copy, if `read` can
/// still read it. A file from a newer Liveperch is never written over.
pub fn save<T>(path: &Path, text: &str, read: impl Fn(&str) -> Result<T, Unreadable>) -> Result<(), String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match read_one(path, &read) {
        Found::Value(_) => {
            let bytes = std::fs::read(path).map_err(|e| format!("could not copy {name}: {e}"))?;
            write_whole(&copy_path(path), &bytes)?;
        }
        Found::Missing => {}
        Found::Unopenable(why) => return Err(format!("{name} is there but {why}; it was not replaced")),
        Found::Unreadable(Unreadable::Newer(format)) => {
            return Err(format!("{name} was written by a newer Liveperch (format {format}) and was not replaced"));
        }
        Found::Unreadable(Unreadable::Bad(_)) => {
            std::fs::rename(path, unused(damaged_path(path)))
                .map_err(|e| format!("{name} is damaged and could not be set aside: {e}"))?;
        }
    }
    write_whole(path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new empty folder for one test, removed when dropped.
    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> TestDir {
            let dir = std::env::temp_dir().join(format!("liveperch-store-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("a test folder");
            TestDir(dir)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A small file in the same form as Liveperch's: `{"format": n, "count": c}`.
    fn read(text: &str) -> Result<u32, Unreadable> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| Unreadable::Bad(e.to_string()))?;
        let format = value["format"].as_u64().ok_or_else(|| Unreadable::Bad("no format".into()))?;
        if format > 1 {
            return Err(Unreadable::Newer(format as u32));
        }
        if format < 1 {
            return Err(Unreadable::Bad(format!("format {format}")));
        }
        value["count"].as_u64().map(|c| c as u32).ok_or_else(|| Unreadable::Bad("no count".into()))
    }

    fn text(count: u32) -> String {
        format!(r#"{{"format": 1, "count": {count}}}"#)
    }

    #[test]
    fn a_saved_file_is_read_back() {
        let dir = TestDir::new("roundtrip");
        let path = dir.0.join("thing.json");
        save(&path, &text(1), read).unwrap();
        assert_eq!(load(&path, read), Loaded { value: Some(1), state: FileState::Ok });
        assert!(!temp_path(&path).exists(), "the temporary file is gone after a save");
    }

    #[test]
    fn nothing_saved_yet_is_not_a_problem() {
        let dir = TestDir::new("missing");
        let loaded = load(&dir.0.join("thing.json"), read);
        assert_eq!(loaded, Loaded { value: None, state: FileState::Missing });
        assert!(!loaded.state.is_trouble());
        assert_eq!(loaded.state.problem("thing.json"), None);
    }

    #[test]
    fn the_second_save_keeps_the_first_as_the_copy() {
        let dir = TestDir::new("copy");
        let path = dir.0.join("thing.json");
        save(&path, &text(1), read).unwrap();
        assert!(!copy_path(&path).exists());
        save(&path, &text(2), read).unwrap();
        assert_eq!(load(&copy_path(&path), read).value, Some(1));
        assert_eq!(load(&path, read).value, Some(2));
    }

    #[test]
    fn a_damaged_file_falls_back_to_the_copy_and_is_kept() {
        for broken in ["", "{\"format\": 1, \"cou", "{\"format\": 1, \"count\": \"three\"}", "{\"format\": 0, \"count\": 3}"] {
            let dir = TestDir::new("damaged");
            let path = dir.0.join("thing.json");
            save(&path, &text(1), read).unwrap();
            save(&path, &text(2), read).unwrap();
            std::fs::write(&path, broken).unwrap();

            let loaded = load(&path, read);
            assert_eq!(loaded.value, Some(1), "the copy is used for {broken:?}");
            assert!(matches!(&loaded.state, FileState::UsedCopy { kept_as: Some(_), copy_saved_at: Some(_), .. }), "{:?}", loaded.state);
            assert_eq!(std::fs::read_to_string(damaged_path(&path)).unwrap(), broken, "the damaged file is kept");
            let problem = loaded.state.problem("thing.json").unwrap();
            assert!(problem.contains("thing.json.damaged") && problem.contains("copy is in use"), "{problem}");
            // The copy was put back in place: the next start reads it, rather than finding nothing.
            assert_eq!(load(&path, read), Loaded { value: Some(1), state: FileState::Ok }, "the next start, for {broken:?}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_opened_is_left_alone_and_not_written_over() {
        let dir = TestDir::new("unopenable");
        let path = dir.0.join("thing.json");
        save(&path, &text(1), read).unwrap();
        save(&path, &text(2), read).unwrap();
        // Something is there that cannot be opened as a file (as when another program holds it).
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();

        let loaded = load(&path, read);
        assert_eq!(loaded.value, Some(1), "the copy is used meanwhile");
        assert!(matches!(&loaded.state, FileState::UsedCopy { kept_as: None, .. }), "{:?}", loaded.state);
        assert!(path.is_dir() && !damaged_path(&path).exists(), "not taken as damaged, not moved");
        assert!(loaded.state.problem("thing.json").unwrap().contains("left where it is"));
        assert!(save(&path, &text(3), read).is_err(), "not written over");
        assert!(path.is_dir());

        std::fs::remove_file(copy_path(&path)).unwrap();
        let loaded = load(&path, read);
        assert_eq!(loaded.value, None);
        assert!(matches!(loaded.state, FileState::Damaged { kept_as: None, .. }), "{:?}", loaded.state);
    }

    #[test]
    fn a_second_damaged_file_does_not_replace_the_first() {
        let dir = TestDir::new("damaged-twice");
        let path = dir.0.join("thing.json");
        for broken in ["first", "second"] {
            std::fs::write(&path, broken).unwrap();
            load(&path, read);
        }
        assert_eq!(std::fs::read_to_string(damaged_path(&path)).unwrap(), "first");
        assert_eq!(std::fs::read_to_string(with_suffix(&damaged_path(&path), ".2")).unwrap(), "second");
    }

    #[test]
    fn a_damaged_file_with_no_copy_is_reported_and_kept() {
        let dir = TestDir::new("nocopy");
        let path = dir.0.join("thing.json");
        std::fs::write(&path, "not json").unwrap();
        let loaded = load(&path, read);
        assert_eq!(loaded.value, None);
        assert!(matches!(loaded.state, FileState::Damaged { kept_as: Some(_), .. }));
        assert!(damaged_path(&path).exists());
        assert!(loaded.state.problem("thing.json").unwrap().contains("no good copy"));
    }

    #[test]
    fn a_damaged_copy_is_not_used() {
        let dir = TestDir::new("badcopy");
        let path = dir.0.join("thing.json");
        std::fs::write(&path, "not json").unwrap();
        std::fs::write(copy_path(&path), "also not json").unwrap();
        let loaded = load(&path, read);
        assert_eq!(loaded.value, None);
        assert!(matches!(loaded.state, FileState::Damaged { .. }));
    }

    #[test]
    fn a_write_that_stopped_half_way_leaves_the_file_as_it_was() {
        let dir = TestDir::new("halfway");
        let path = dir.0.join("thing.json");
        save(&path, &text(1), read).unwrap();
        // What is left when a write stops before the move: only the temporary file.
        std::fs::write(temp_path(&path), "{\"format\": 1, \"co").unwrap();
        assert_eq!(load(&path, read), Loaded { value: Some(1), state: FileState::Ok });
        save(&path, &text(2), read).unwrap();
        assert_eq!(load(&path, read).value, Some(2));
    }

    #[test]
    fn a_file_from_a_newer_version_is_kept_and_never_overwritten() {
        let dir = TestDir::new("newer");
        let path = dir.0.join("thing.json");
        save(&path, &text(1), read).unwrap();
        save(&path, &text(2), read).unwrap();
        let newer = r#"{"format": 2, "count": 9, "extra": true}"#;
        std::fs::write(&path, newer).unwrap();

        // Saving over it is refused.
        assert!(save(&path, &text(3), read).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), newer);

        let loaded = load(&path, read);
        assert_eq!(loaded.value, Some(1), "the older copy is used");
        assert!(matches!(loaded.state, FileState::Newer { format: 2, kept_as: Some(_), used_copy: true }));
        assert_eq!(std::fs::read_to_string(newer_path(&path, 2)).unwrap(), newer, "the newer file is kept");
        assert!(loaded.state.problem("thing.json").unwrap().contains("thing.json.format-2"));
        assert_eq!(load(&path, read).value, Some(1), "the older copy is in place for the next start");
    }

    #[test]
    fn saving_over_a_damaged_file_keeps_the_damaged_one() {
        let dir = TestDir::new("saveover");
        let path = dir.0.join("thing.json");
        std::fs::write(&path, "not json").unwrap();
        save(&path, &text(1), read).unwrap();
        assert_eq!(std::fs::read_to_string(damaged_path(&path)).unwrap(), "not json");
        assert!(!copy_path(&path).exists(), "a damaged file never becomes the copy");
        assert_eq!(load(&path, read).value, Some(1));
    }
}
