//! Records of Liveperch itself stopping unexpectedly (a panic). Issue #19, docs/design.ja.md
//! 14.7 step 1 and 14.9, in the same form as kajisho5/Livecanary's `crash.rs` (its chapter 20.6
//! point 6).
//!
//! They are kept on this PC only, in the `crashes` folder of Liveperch's own folder, and are never
//! sent anywhere. The person can write them into one text file, at a place they pick, to hand to
//! someone if they choose to (`report_text`).

use crate::export::Lang;
use crate::record::WallTime;
use crate::selfcheck::{FileCheck, FolderCheck, SelfCheck};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The number of the record's shape.
pub const FORMAT: u32 = 1;
pub const FOLDER: &str = "crashes";
/// Where the time of the newest record the person has seen is kept, inside [`FOLDER`].
const SEEN: &str = "seen.json";
/// How long a record is kept, and how many at most (as Livecanary).
pub const KEEP: Duration = Duration::from_secs(30 * 24 * 60 * 60);
pub const KEEP_RECORDS: usize = 50;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CrashRecord {
    pub format: u32,
    /// When, in milliseconds since 1970 on this PC's clock.
    pub at: WallTime,
    pub app_version: String,
    /// The operating system and the processor, as Rust names them (`windows x86_64`).
    pub os: String,
    /// The error text. It can hold folder names from this PC.
    pub message: String,
    /// Where in Liveperch's source it stopped, as `file:line`.
    pub location: Option<String>,
}

/// The records that could be read, newest first, how many files could not be read, and how many
/// of the records are newer than the person has seen.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct CrashList {
    pub records: Vec<CrashRecord>,
    pub unreadable: usize,
    pub unseen: usize,
}

/// Replaces the person's home folder in a text with `~`, so that their user name does not go
/// into a record just because a path was part of an error text.
pub fn hide_home(text: &str, home: Option<&str>) -> String {
    match home
        .map(|h| h.trim_end_matches(['/', '\\']))
        .filter(|h| h.len() > 3)
    {
        Some(home) => text.replace(home, "~"),
        None => text.to_string(),
    }
}

pub fn new_record(
    now: SystemTime,
    app_version: &str,
    message: &str,
    location: Option<String>,
    home: Option<&str>,
) -> CrashRecord {
    CrashRecord {
        format: FORMAT,
        at: WallTime::from_system(now),
        app_version: app_version.to_string(),
        os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        message: hide_home(message, home),
        location: location.map(|l| hide_home(&l, home)),
    }
}

/// Writes one record into `<dir>/crashes`. A record already there is never replaced.
pub fn write(dir: &Path, record: &CrashRecord) -> Result<PathBuf, String> {
    let folder = dir.join(FOLDER);
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("could not make the folder for crash records: {e}"))?;
    let stem = format!("crash-{}", record.at.0);
    let path = (1u32..)
        .map(|n| {
            folder.join(if n == 1 {
                format!("{stem}.json")
            } else {
                format!("{stem}-{n}.json")
            })
        })
        .find(|p| !p.exists())
        .unwrap_or_else(|| folder.join(format!("{stem}.json")));
    let text = serde_json::to_string_pretty(record)
        .map_err(|e| format!("could not put the crash record into words: {e}"))?;
    crate::store::write_whole(&path, text.as_bytes())?;
    Ok(path)
}

fn record_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir.join(FOLDER)) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("crash-") && n.ends_with(".json"))
        })
        .collect()
}

fn read_record(path: &Path) -> Option<CrashRecord> {
    let record: CrashRecord = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    (record.format == FORMAT).then_some(record)
}

/// The time of the newest record the person has seen, if they have seen any.
fn seen(dir: &Path) -> Option<WallTime> {
    serde_json::from_str(&std::fs::read_to_string(dir.join(FOLDER).join(SEEN)).ok()?).ok()
}

/// Every record in `<dir>/crashes`, newest first.
pub fn list(dir: &Path) -> CrashList {
    let mut records = Vec::new();
    let mut unreadable = 0;
    for path in record_files(dir) {
        match read_record(&path) {
            Some(record) => records.push(record),
            None => unreadable += 1,
        }
    }
    records.sort_by_key(|r| std::cmp::Reverse(r.at));
    let seen = seen(dir);
    let unseen = records
        .iter()
        .filter(|r| seen.is_none_or(|s| r.at > s))
        .count();
    CrashList {
        records,
        unreadable,
        unseen,
    }
}

/// The person has seen every record there is now.
pub fn mark_seen(dir: &Path) -> Result<(), String> {
    let Some(newest) = list(dir).records.first().map(|r| r.at) else {
        return Ok(());
    };
    let text = serde_json::to_string(&newest).map_err(|e| e.to_string())?;
    crate::store::write_whole(&dir.join(FOLDER).join(SEEN), text.as_bytes())
}

/// Removes records older than [`KEEP`], and the oldest beyond [`KEEP_RECORDS`]. A file that
/// cannot be read is left alone: it is counted on the screen instead.
pub fn remove_old(dir: &Path, now: SystemTime) -> Result<usize, String> {
    let cutoff = WallTime::from_system(now.checked_sub(KEEP).unwrap_or(SystemTime::UNIX_EPOCH));
    let mut dated: Vec<(WallTime, PathBuf)> = record_files(dir)
        .into_iter()
        .filter_map(|p| read_record(&p).map(|r| (r.at, p)))
        .collect();
    dated.sort_by_key(|d| std::cmp::Reverse(d.0));
    let mut removed = 0;
    for (i, (at, path)) in dated.iter().enumerate() {
        if *at < cutoff || i >= KEEP_RECORDS {
            std::fs::remove_file(path)
                .map_err(|e| format!("could not remove an old crash record: {e}"))?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// One text file with the self-check and the crash records, for the person to hand to someone
/// if they choose to. Times are written with `offset_minutes` (this PC's offset from UTC). The
/// headings follow the screen's language; the lines under them are in English, as the records are.
pub fn report_text(
    check: &SelfCheck,
    fonts_missing: &[String],
    crashes: &CrashList,
    app_version: &str,
    lang: Lang,
    written_at: SystemTime,
    offset_minutes: i32,
) -> String {
    let ja = lang == Lang::Ja;
    let at = |t: WallTime| crate::export::wall_text(t, offset_minutes);
    let mut out = Vec::new();
    out.push(if ja {
        "Liveperch の自己点検と、予期せず止まったときの記録".to_string()
    } else {
        "Liveperch: self-check, and when it stopped unexpectedly".to_string()
    });
    out.push(format!(
        "{} {app_version}",
        if ja { "バージョン" } else { "Version" }
    ));
    out.push(format!(
        "{} {}",
        if ja {
            "書き出した時刻"
        } else {
            "Written at"
        },
        at(WallTime::from_system(written_at))
    ));
    out.push(if ja {
        "この PC にだけ残していた内容です。Liveperch はどこにも送っていません。".to_string()
    } else {
        "Kept on this PC only. Liveperch has sent this nowhere.".to_string()
    });
    out.push(String::new());
    out.push(format!(
        "[{}] {}",
        if ja { "自己点検" } else { "Self-check" },
        at(check.checked_at)
    ));
    let fonts = if fonts_missing.is_empty() {
        "ok".to_string()
    } else {
        format!("not loaded: {}", fonts_missing.join(", "))
    };
    out.push(format!("fonts: {fonts}"));
    for (name, file) in [
        ("units.json", &check.units),
        ("settings.json", &check.settings),
    ] {
        out.push(format!("{name}: {}", file_line(file)));
    }
    out.push(format!(
        "records: {}",
        match &check.records {
            FolderCheck::Writable => "writable".to_string(),
            FolderCheck::NotWritable { detail } => format!("not writable ({detail})"),
        }
    ));
    if let Some(p) = &check.old_records_problem {
        out.push(format!("old records: {p}"));
    }
    out.push(String::new());
    out.push(format!(
        "[{}] {}",
        if ja {
            "予期せず止まったときの記録"
        } else {
            "When Liveperch stopped unexpectedly"
        },
        crashes.records.len()
    ));
    if crashes.unreadable > 0 {
        out.push(format!("unreadable files: {}", crashes.unreadable));
    }
    for r in &crashes.records {
        out.push(String::new());
        out.push(format!("{}  {}  {}", at(r.at), r.app_version, r.os));
        out.push(r.message.clone());
        if let Some(l) = &r.location {
            out.push(l.clone());
        }
    }
    out.push(String::new());
    out.join("\n")
}

/// Where the unreadable file is now. Left in place when it could not be opened or moved; it is
/// then never written over (core `store`).
fn kept_line(kept_as: &Option<String>) -> String {
    match kept_as {
        Some(name) => format!("kept as {name}"),
        None => "left where it is".to_string(),
    }
}

fn file_line(file: &FileCheck) -> String {
    match file {
        FileCheck::Ok => "ok".into(),
        FileCheck::Missing => "not saved yet".into(),
        FileCheck::UsedCopy { why, kept_as, .. } => format!("not read ({why}); {}; the last good copy is in use", kept_line(kept_as)),
        FileCheck::Damaged { why, kept_as } => format!("not read ({why}); {}; no good copy", kept_line(kept_as)),
        FileCheck::Newer {
            format,
            kept_as,
            used_copy,
        } => {
            format!("written by a newer Liveperch (format {format}); kept as {}; copy in use: {used_copy}", kept_as.as_deref().unwrap_or("-"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDir(PathBuf);
    impl TestDir {
        fn new(name: &str) -> TestDir {
            let dir =
                std::env::temp_dir().join(format!("liveperch-crash-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            TestDir(dir)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn at(days_ago: u64, now: SystemTime) -> SystemTime {
        now - Duration::from_secs(days_ago * 24 * 60 * 60)
    }

    #[test]
    fn the_home_folder_does_not_go_into_a_record() {
        let r = new_record(
            SystemTime::now(),
            "0.2.0",
            "could not open /home/sample/records/x.jsonl",
            Some("/home/sample/src/main.rs:1".into()),
            Some("/home/sample/"),
        );
        assert_eq!(r.message, "could not open ~/records/x.jsonl");
        assert_eq!(r.location.as_deref(), Some("~/src/main.rs:1"));
        assert_eq!(
            hide_home("C:\\Users\\sample\\a", Some("C:\\Users\\sample")),
            "~\\a"
        );
        assert_eq!(
            hide_home("/a/b", Some("/")),
            "/a/b",
            "a home that is too short is not replaced"
        );
    }

    #[test]
    fn records_are_listed_newest_first_and_counted_until_seen() {
        let dir = TestDir::new("list");
        let now = SystemTime::now();
        assert_eq!(list(&dir.0), CrashList::default(), "no folder: no records");
        write(
            &dir.0,
            &new_record(at(2, now), "0.2.0", "first", None, None),
        )
        .unwrap();
        write(
            &dir.0,
            &new_record(at(1, now), "0.2.0", "second", None, None),
        )
        .unwrap();
        std::fs::write(dir.0.join(FOLDER).join("crash-1.json"), "not json").unwrap();
        let listed = list(&dir.0);
        assert_eq!(
            listed
                .records
                .iter()
                .map(|r| r.message.as_str())
                .collect::<Vec<_>>(),
            ["second", "first"]
        );
        assert_eq!((listed.unreadable, listed.unseen), (1, 2));

        mark_seen(&dir.0).unwrap();
        assert_eq!(list(&dir.0).unseen, 0);
        write(&dir.0, &new_record(now, "0.2.0", "third", None, None)).unwrap();
        assert_eq!(list(&dir.0).unseen, 1);
    }

    #[test]
    fn two_records_at_the_same_time_are_both_kept() {
        let dir = TestDir::new("same");
        let now = SystemTime::now();
        write(&dir.0, &new_record(now, "0.2.0", "a", None, None)).unwrap();
        write(&dir.0, &new_record(now, "0.2.0", "b", None, None)).unwrap();
        assert_eq!(list(&dir.0).records.len(), 2);
    }

    #[test]
    fn old_records_and_those_beyond_the_limit_are_removed() {
        let dir = TestDir::new("old");
        let now = SystemTime::now();
        write(&dir.0, &new_record(at(31, now), "0.2.0", "old", None, None)).unwrap();
        for i in 0..KEEP_RECORDS + 2 {
            write(
                &dir.0,
                &new_record(
                    now - Duration::from_secs(i as u64 + 1),
                    "0.2.0",
                    &format!("n{i}"),
                    None,
                    None,
                ),
            )
            .unwrap();
        }
        std::fs::write(dir.0.join(FOLDER).join("crash-1.json"), "not json").unwrap();
        assert_eq!(remove_old(&dir.0, now).unwrap(), 3);
        let listed = list(&dir.0);
        assert_eq!(listed.records.len(), KEEP_RECORDS);
        assert_eq!(
            listed.records.last().unwrap().message,
            format!("n{}", KEEP_RECORDS - 1)
        );
        assert_eq!(listed.unreadable, 1, "an unreadable file is left alone");
    }

    #[test]
    fn the_report_holds_the_check_and_every_record_with_the_times_of_this_pc() {
        // 2026-12-03 12:14:00 UTC, written on a PC at UTC+09:00.
        let t = WallTime(1_796_300_040_000);
        let check = SelfCheck {
            checked_at: t,
            units: FileCheck::UsedCopy {
                why: "expected value at line 1".into(),
                kept_as: Some("units.json.damaged".into()),
                copy_saved_at: None,
            },
            settings: FileCheck::Missing,
            records: FolderCheck::Writable,
            old_records_problem: None,
        };
        let record = CrashRecord {
            format: FORMAT,
            at: t,
            app_version: "0.2.0".into(),
            os: "windows x86_64".into(),
            message: "boom".into(),
            location: Some("src/main.rs:1".into()),
        };
        let crashes = CrashList {
            records: vec![record],
            unreadable: 1,
            unseen: 1,
        };
        let text = report_text(
            &check,
            &["IBM Plex Sans JP 600".into()],
            &crashes,
            "0.2.0",
            Lang::Ja,
            SystemTime::UNIX_EPOCH + Duration::from_millis(t.0),
            9 * 60,
        );
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "Liveperch の自己点検と、予期せず止まったときの記録"
        );
        assert_eq!(lines[2], "書き出した時刻 2026-12-03 21:14:00 UTC+09:00");
        for line in [
            "[自己点検] 2026-12-03 21:14:00 UTC+09:00",
            "fonts: not loaded: IBM Plex Sans JP 600",
            "units.json: not read (expected value at line 1); kept as units.json.damaged; the last good copy is in use",
            "settings.json: not saved yet",
            "records: writable",
            "[予期せず止まったときの記録] 1",
            "unreadable files: 1",
            "2026-12-03 21:14:00 UTC+09:00  0.2.0  windows x86_64",
            "boom",
            "src/main.rs:1",
        ] {
            assert!(lines.contains(&line), "missing {line:?} in:\n{text}");
        }
    }
}
