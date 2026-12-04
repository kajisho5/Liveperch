//! The check Liveperch makes of itself each time it starts (issue #19, docs/design.ja.md 14.7
//! step 1 and 14.9; kajisho5/Livecanary's chapter 20.6 point 3). It never fetches anything to
//! fix what is missing: it only says what it found. The typefaces are checked in the window,
//! where they are used.

use crate::record::WallTime;
use crate::store::FileState;
use serde::Serialize;
use std::path::Path;

/// What was found when one of Liveperch's own files was read (`store`), as the window shows it.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileCheck {
    Ok,
    Missing,
    UsedCopy {
        why: String,
        kept_as: Option<String>,
        copy_saved_at: Option<WallTime>,
    },
    Damaged {
        why: String,
        kept_as: Option<String>,
    },
    Newer {
        format: u32,
        kept_as: Option<String>,
        used_copy: bool,
    },
}

fn file_name(path: &Option<std::path::PathBuf>) -> Option<String> {
    path.as_deref()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned())
}

impl From<&FileState> for FileCheck {
    fn from(state: &FileState) -> FileCheck {
        match state {
            FileState::Ok => FileCheck::Ok,
            FileState::Missing => FileCheck::Missing,
            FileState::UsedCopy {
                why,
                kept_as,
                copy_saved_at,
            } => FileCheck::UsedCopy {
                why: why.clone(),
                kept_as: file_name(kept_as),
                copy_saved_at: copy_saved_at.map(WallTime::from_system),
            },
            FileState::Damaged { why, kept_as } => FileCheck::Damaged {
                why: why.clone(),
                kept_as: file_name(kept_as),
            },
            FileState::Newer {
                format,
                kept_as,
                used_copy,
            } => FileCheck::Newer {
                format: *format,
                kept_as: file_name(kept_as),
                used_copy: *used_copy,
            },
        }
    }
}

impl FileCheck {
    pub fn is_trouble(&self) -> bool {
        !matches!(self, FileCheck::Ok | FileCheck::Missing)
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FolderCheck {
    Writable,
    NotWritable { detail: String },
}

/// The result of the check, for the self-check screen.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct SelfCheck {
    pub checked_at: WallTime,
    /// `units.json`: the registered units.
    pub units: FileCheck,
    /// `settings.json`: the notices outside the window.
    pub settings: FileCheck,
    /// The `records` folder.
    pub records: FolderCheck,
    /// Old records could not be removed at the start.
    pub old_records_problem: Option<String>,
}

impl SelfCheck {
    /// How many of the things checked here need a look. The window adds the typefaces.
    pub fn troubles(&self) -> usize {
        usize::from(self.units.is_trouble())
            + usize::from(self.settings.is_trouble())
            + usize::from(
                matches!(self.records, FolderCheck::NotWritable { .. })
                    || self.old_records_problem.is_some(),
            )
    }
}

/// Checks that files can be written in `dir`, by writing a small file and removing it.
pub fn can_write(dir: &Path) -> FolderCheck {
    let probe = dir.join(".write-test");
    let result = crate::store::write_whole(&probe, b"ok").and_then(|()| {
        std::fs::remove_file(&probe).map_err(|e| format!("could not remove the test file: {e}"))
    });
    match result {
        Ok(()) => FolderCheck::Writable,
        Err(detail) => FolderCheck::NotWritable { detail },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn troubles_count_each_file_and_the_folder_once() {
        let mut check = SelfCheck {
            checked_at: WallTime(0),
            units: FileCheck::Ok,
            settings: FileCheck::Missing,
            records: FolderCheck::Writable,
            old_records_problem: None,
        };
        assert_eq!(check.troubles(), 0, "nothing saved yet is not a trouble");
        check.units = FileCheck::Damaged {
            why: "x".into(),
            kept_as: Some("units.json.damaged".into()),
        };
        check.records = FolderCheck::NotWritable {
            detail: "denied".into(),
        };
        check.old_records_problem = Some("denied".into());
        assert_eq!(check.troubles(), 2);
    }

    #[test]
    fn a_file_state_keeps_only_the_names_of_the_files() {
        let state = FileState::Damaged {
            why: "x".into(),
            kept_as: Some(PathBuf::from("/data/units.json.damaged.2")),
        };
        assert_eq!(
            FileCheck::from(&state),
            FileCheck::Damaged {
                why: "x".into(),
                kept_as: Some("units.json.damaged.2".into())
            }
        );
    }

    #[test]
    fn a_folder_that_can_be_written_passes_and_one_that_is_missing_does_not() {
        let dir = std::env::temp_dir().join(format!("liveperch-selfcheck-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(can_write(&dir), FolderCheck::Writable);
        assert!(!dir.join(".write-test").exists());
        assert!(matches!(
            can_write(&dir.join("not-there")),
            FolderCheck::NotWritable { .. }
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
