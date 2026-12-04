//! The record: what was read, second by second, and what happened (docs/design.ja.md chapter 8).
//!
//! - One file per stream, in Liveperch's own folder. Lines are only ever added.
//! - The file is JSON Lines: one JSON object a line. The first line says the record's format, so
//!   a file of another format is refused with the reason. A line is complete or it is not there:
//!   if Liveperch stops in the middle of writing one, the lines before it are still read.
//! - A time when the unit was not read has no lines. It is marked with the events "not read" and
//!   "read again", and the numbers on either side are never joined.
//! - Numbers are kept exactly as the unit returned them: not rounded, not smoothed.
//! - No field holds a stream key, a passphrase or a destination URL (they are never read).
//! - Times are this PC's clock, in milliseconds since 1970-01-01 UTC.

use crate::alert::{Kind, Level};
use crate::reading::{Livestream, UnitStatus};
use crate::state::STALE_AFTER;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The format of the record files this version writes and reads.
pub const FORMAT: u32 = 1;

/// How long record files are kept unless the setting says otherwise. A provisional value
/// (docs/design.ja.md chapter 8: 30 days, changeable in the settings).
pub const KEEP_DEFAULT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Every record file starts with this and ends with [`EXTENSION`]. Only such files are removed.
const PREFIX: &str = "liveperch-";
const EXTENSION: &str = ".jsonl";

/// A time on this PC's clock: milliseconds since 1970-01-01 00:00 UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WallTime(pub u64);

impl WallTime {
    /// A clock before 1970 is taken as 1970.
    pub fn from_system(time: SystemTime) -> WallTime {
        WallTime(time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64))
    }

    fn since(self, earlier: WallTime) -> Duration {
        Duration::from_millis(self.0.saturating_sub(earlier.0))
    }
}

/// The first line of a record file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    #[serde(rename = "liveperch_record")]
    pub format: u32,
    pub started_at: WallTime,
    pub unit_name: String,
    pub unit_address: String,
    /// From `/system/product`, if the unit returned it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub software_version: Option<String>,
}

/// One reading, as the unit returned it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub t: WallTime,
    /// The unit's word, untranslated.
    pub status: String,
    pub bitrate: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<u64>,
}

impl Sample {
    pub fn new(t: WallTime, reading: &Livestream) -> Sample {
        Sample {
            t,
            status: reading.status.word().to_owned(),
            bitrate: reading.bitrate,
            duration: reading.duration,
            cache: reading.cache,
        }
    }
}

/// Something that happened (docs/design.ja.md chapter 8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    /// The unit's status changed. Both are the unit's words.
    StatusChanged { t: WallTime, from: String, to: String },
    /// The unit stopped being read (no reply for 3 seconds). No lines until "read again".
    NotRead { t: WallTime },
    /// The unit is read again.
    ReadAgain { t: WallTime },
    /// A notice was raised.
    NoticeRaised { t: WallTime, kind: NoticeKind },
    /// A notice is over.
    NoticeOver { t: WallTime, kind: NoticeKind },
    /// The person pressed "acknowledged".
    Acknowledged { t: WallTime, kind: NoticeKind },
}

impl Event {
    pub fn t(&self) -> WallTime {
        match self {
            Event::StatusChanged { t, .. }
            | Event::NotRead { t }
            | Event::ReadAgain { t }
            | Event::NoticeRaised { t, .. }
            | Event::NoticeOver { t, .. }
            | Event::Acknowledged { t, .. } => *t,
        }
    }
}

/// [`Kind`] as it is written in a record. Its own type, so that renaming a rule in the code
/// cannot change files already written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    CacheRose,
    CacheStayedHigh,
    Interrupted,
    CacheVeryHigh,
    CacheFillingFast,
    NotReadWhileStreaming,
}

impl From<Kind> for NoticeKind {
    fn from(kind: Kind) -> NoticeKind {
        match kind {
            Kind::CacheRose => NoticeKind::CacheRose,
            Kind::CacheStayedHigh => NoticeKind::CacheStayedHigh,
            Kind::Interrupted => NoticeKind::Interrupted,
            Kind::CacheVeryHigh => NoticeKind::CacheVeryHigh,
            Kind::CacheFillingFast => NoticeKind::CacheFillingFast,
            Kind::NotReadWhileStreaming => NoticeKind::NotReadWhileStreaming,
        }
    }
}

impl NoticeKind {
    /// How strong the notice is, as in [`Kind::level`].
    pub fn level(self) -> Level {
        let kind = match self {
            NoticeKind::CacheRose => Kind::CacheRose,
            NoticeKind::CacheStayedHigh => Kind::CacheStayedHigh,
            NoticeKind::Interrupted => Kind::Interrupted,
            NoticeKind::CacheVeryHigh => Kind::CacheVeryHigh,
            NoticeKind::CacheFillingFast => Kind::CacheFillingFast,
            NoticeKind::NotReadWhileStreaming => Kind::NotReadWhileStreaming,
        };
        kind.level()
    }
}

/// One line after the header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Sample(Sample),
    Event(Event),
}

/// Whether a reading starts a new stream, and so a new file: the unit left Idle, or Liveperch
/// started reading it while it was not Idle.
pub fn starts_a_stream(before: Option<&UnitStatus>, now: &UnitStatus) -> bool {
    *now != UnitStatus::Idle && before.is_none_or(|b| *b == UnitStatus::Idle)
}

/// Whether a reading ends the stream: the unit is Idle again. That reading is the file's last.
pub fn ends_a_stream(now: &UnitStatus) -> bool {
    *now == UnitStatus::Idle
}

/// Adds lines to one record file.
#[derive(Debug)]
pub struct Writer {
    file: File,
    path: PathBuf,
}

impl Writer {
    /// Makes a new record file in `folder` and writes the header. An existing file is never
    /// opened again or written over.
    pub fn create(folder: &Path, header: &Header) -> io::Result<Writer> {
        let path = folder.join(file_name(header));
        let file = OpenOptions::new().append(true).create_new(true).open(&path)?;
        let mut writer = Writer { file, path };
        writer.line(&serde_json::to_value(header).map_err(io::Error::other)?)?;
        Ok(writer)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn sample(&mut self, sample: &Sample) -> io::Result<()> {
        self.line(&serde_json::to_value(sample).map_err(io::Error::other)?)
    }

    pub fn event(&mut self, event: &Event) -> io::Result<()> {
        self.line(&serde_json::to_value(event).map_err(io::Error::other)?)
    }

    /// One line, written with one call, so a line is either whole or cut at its end.
    fn line(&mut self, value: &Value) -> io::Result<()> {
        let mut text = value.to_string();
        text.push('\n');
        self.file.write_all(text.as_bytes())
    }
}

/// `liveperch-20261204T073015Z-192.0.2.21.jsonl`: the start in UTC, and the unit's address with
/// any character that is not safe in a file name replaced.
fn file_name(header: &Header) -> String {
    let address: String = header
        .unit_address
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' })
        .collect();
    format!("{PREFIX}{}-{address}{EXTENSION}", utc_stamp(header.started_at))
}

/// `20261204T073015Z`.
fn utc_stamp(t: WallTime) -> String {
    let secs = t.0 / 1000;
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Days since 1970-01-01 to a date (H. Hinnant, "chrono-Compatible Low-Level Date Algorithms").
pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// A record as read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub header: Header,
    pub lines: Vec<Line>,
    /// The last line was cut in the middle (Liveperch stopped while writing it). It is left out;
    /// every line before it is here.
    pub cut_short: bool,
}

/// Why a record file was not read.
#[derive(Debug)]
pub enum RecordError {
    Open(io::Error),
    /// The file is empty.
    Empty,
    /// The first line is not a record header.
    NoHeader(String),
    /// Written in another format.
    UnknownFormat(u32),
    /// A line before the last one is broken. Line numbers count from 1, the header included.
    BrokenLine { line: usize, reason: String },
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecordError::Open(e) => write!(f, "the record could not be opened: {e}"),
            RecordError::Empty => f.write_str("the record is empty"),
            RecordError::NoHeader(e) => write!(f, "this is not a Liveperch record: {e}"),
            RecordError::UnknownFormat(n) => write!(f, "the record has format {n}; this version reads format {FORMAT}"),
            RecordError::BrokenLine { line, reason } => write!(f, "line {line} of the record is broken: {reason}"),
        }
    }
}

impl std::error::Error for RecordError {}

pub fn read(path: &Path) -> Result<Record, RecordError> {
    from_text(&fs::read_to_string(path).map_err(RecordError::Open)?)
}

pub fn from_text(text: &str) -> Result<Record, RecordError> {
    let mut rows = text.split_inclusive('\n').enumerate();
    let (_, first) = rows.next().ok_or(RecordError::Empty)?;

    #[derive(Deserialize)]
    struct FormatOnly {
        liveperch_record: u32,
    }
    let format = serde_json::from_str::<FormatOnly>(first)
        .map_err(|e| RecordError::NoHeader(e.to_string()))?
        .liveperch_record;
    if format != FORMAT {
        return Err(RecordError::UnknownFormat(format));
    }
    let header: Header = serde_json::from_str(first).map_err(|e| RecordError::NoHeader(e.to_string()))?;

    let mut lines = Vec::new();
    let mut cut_short = false;
    for (index, row) in rows {
        match line_from(row) {
            Ok(line) => lines.push(line),
            // Only the last line can be cut: it has no line end.
            Err(_) if !row.ends_with('\n') => cut_short = true,
            Err(reason) => return Err(RecordError::BrokenLine { line: index + 1, reason }),
        }
    }
    Ok(Record { header, lines, cut_short })
}

fn line_from(row: &str) -> Result<Line, String> {
    let value: Value = serde_json::from_str(row).map_err(|e| e.to_string())?;
    if value.get("event").is_some() {
        serde_json::from_value(value).map(Line::Event).map_err(|e| e.to_string())
    } else {
        serde_json::from_value(value).map(Line::Sample).map_err(|e| e.to_string())
    }
}

/// A piece of a time range, for the graphs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece<'a> {
    /// Readings without a gap between them.
    Read(Vec<&'a Sample>),
    /// No readings between these two times. The graph's line is cut here.
    NotRead { from: WallTime, to: WallTime },
}

/// The readings from `from` to `to` (both included), cut where the unit was not read: where a
/// "not read" event lies between two readings, where two readings are 3 seconds or more apart,
/// or where this PC's clock went back between them.
pub fn range(record: &Record, from: WallTime, to: WallTime) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut run: Vec<&Sample> = Vec::new();
    let mut not_read_since_last = false;
    for line in &record.lines {
        match line {
            Line::Event(Event::NotRead { .. }) => not_read_since_last = true,
            Line::Event(_) => {}
            Line::Sample(sample) if sample.t < from || sample.t > to => {}
            Line::Sample(sample) => {
                if let Some(last) = run.last() {
                    if not_read_since_last || sample.t.since(last.t) >= STALE_AFTER || sample.t < last.t {
                        let gap = Piece::NotRead { from: last.t, to: sample.t };
                        pieces.push(Piece::Read(std::mem::take(&mut run)));
                        pieces.push(gap);
                    }
                }
                not_read_since_last = false;
                run.push(sample);
            }
        }
    }
    if !run.is_empty() {
        pieces.push(Piece::Read(run));
    }
    pieces
}

/// The record file in `folder` of the unit at `address` that started last: the stream going on,
/// or the last one. Only the first line of each record file is read. A file whose first line is
/// not a header of this format is passed over (it is not this version's record).
pub fn latest_of(folder: &Path, address: &str) -> io::Result<Option<PathBuf>> {
    let mut latest: Option<(WallTime, PathBuf)> = None;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !(name.starts_with(PREFIX) && name.ends_with(EXTENSION)) || !entry.file_type()?.is_file() {
            continue;
        }
        let mut first = String::new();
        io::BufRead::read_line(&mut io::BufReader::new(File::open(entry.path())?), &mut first)?;
        let Ok(header) = serde_json::from_str::<Header>(&first) else { continue };
        if header.format != FORMAT || header.unit_address != address {
            continue;
        }
        if latest.as_ref().is_none_or(|(t, _)| header.started_at > *t) {
            latest = Some((header.started_at, entry.path()));
        }
    }
    Ok(latest.map(|(_, path)| path))
}

/// Removes the record files in `folder` that were last written more than `keep` before `now`.
/// Only files named like a record are touched; nothing outside `folder` is. Returns what was
/// removed.
pub fn remove_old(folder: &Path, keep: Duration, now: SystemTime) -> io::Result<Vec<PathBuf>> {
    let mut removed = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !(name.starts_with(PREFIX) && name.ends_with(EXTENSION)) || !entry.file_type()?.is_file() {
            continue;
        }
        let written = entry.metadata()?.modified()?;
        if now.duration_since(written).is_ok_and(|age| age > keep) {
            fs::remove_file(entry.path())?;
            removed.push(entry.path());
        }
    }
    Ok(removed)
}
