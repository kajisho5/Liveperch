//! Reading GitHub's answer about Liveperch's newest release (issue #19, docs/design.ja.md 14.10,
//! the same as kajisho5/Livecanary's `release.rs`, its chapter 22). Only the reading: nothing
//! here connects, and the app does not call it yet (14.7 step 3).
//!
//! When the app asks (14.7 step 3), it asks the one fixed address below and sends nothing about
//! the PC: the request carries only `User-Agent: Liveperch`, without the version. No update is
//! downloaded: the person installs a new version by hand from the release page.

use crate::record::WallTime;
use crate::update::{offer, Offer};
use semver::Version;
use serde::{Deserialize, Serialize};

/// The one address Liveperch will ask. GitHub answers with the newest release that is neither a
/// draft nor a pre-release, or 404 when there is none
/// (https://docs.github.com/en/rest/releases/releases).
pub const LATEST_URL: &str = "https://api.github.com/repos/kajisho5/Liveperch/releases/latest";
/// A release page must start with this, or it is not shown or opened.
pub const PAGE_PREFIX: &str = "https://github.com/kajisho5/Liveperch/releases/";
/// GitHub's REST API needs a User-Agent
/// (https://docs.github.com/en/rest/using-the-rest-api/getting-started-with-the-rest-api).
/// It does not carry the version, so that nothing about this PC is told.
pub const USER_AGENT: &str = "Liveperch";

/// Which installer fits this PC.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Os {
    Windows,
    Macos,
    Other,
}

impl Os {
    pub fn this() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Other
        }
    }

    /// The end of the name of the installer built for this system (`.github/workflows/build.yml`):
    /// `Liveperch_0.3.0_x64-setup.exe`; on a Mac, the notarized `Liveperch-0.3.0.dmg` from
    /// kajisho5/runway (0.2.0's was `Liveperch_0.2.0_aarch64.dmg`). A release holds one `.dmg`
    /// only: there is no Mac app for Intel (chapter 17).
    fn installer_suffix(self) -> Option<&'static str> {
        match self {
            Os::Windows => Some("_x64-setup.exe"),
            Os::Macos => Some(".dmg"),
            Os::Other => None,
        }
    }
}

/// The newest published version, as GitHub described it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// When it was published.
    pub published: WallTime,
    /// The release page. Always starts with [`PAGE_PREFIX`].
    pub page: String,
    /// The installer for this PC, if the release has one.
    pub file: Option<String>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    published_at: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

/// Reads GitHub's answer for the latest release. Anything without the expected shape is an
/// error, never "nothing newer".
pub fn parse_latest(body: &str, os: Os) -> Result<Release, String> {
    let answer: Answer = serde_json::from_str(body).map_err(|e| format!("GitHub's answer could not be read: {e}"))?;
    let tag = answer.tag_name.strip_prefix('v').unwrap_or(&answer.tag_name);
    let version = Version::parse(tag).map_err(|e| format!("the release name {:?} is not a version: {e}", answer.tag_name))?;
    if !version.pre.is_empty() {
        return Err(format!("the latest release {version} is marked as a test version"));
    }
    if !answer.html_url.starts_with(PAGE_PREFIX) || answer.html_url.contains(char::is_whitespace) {
        return Err(format!("the release page {:?} is not on Liveperch's GitHub", answer.html_url));
    }
    let published = answer.published_at.as_deref().ok_or("the release has no publication date")?;
    let published = utc_time(published).ok_or_else(|| format!("the publication date {published:?} could not be read"))?;
    let file = os
        .installer_suffix()
        .and_then(|suffix| answer.assets.iter().find(|a| a.name.ends_with(suffix)).map(|a| a.name.clone()));
    Ok(Release { version: version.to_string(), published, page: answer.html_url, file })
}

/// `2026-12-04T10:57:33Z`, the form GitHub's REST API gives its times in (UTC, ISO 8601). Any
/// other form is not read.
fn utc_time(text: &str) -> Option<WallTime> {
    let b = text.as_bytes();
    if b.len() != 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<u32> {
        let part = text.get(from..to)?;
        part.bytes().all(|c| c.is_ascii_digit()).then(|| part.parse().ok())?
    };
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1970..=9999).contains(&y) || !(1..=12).contains(&m) || hh > 23 || mm > 59 || ss > 59 {
        return None;
    }
    let days = days_from_civil(i64::from(y), m, d)?;
    let secs = days * 86_400 + i64::from(hh * 3600 + mm * 60 + ss);
    u64::try_from(secs).ok().map(|s| WallTime(s * 1000))
}

/// Days since 1970-01-01 of a date in the proleptic Gregorian calendar, or `None` for a day that
/// is not in the month. (Howard Hinnant's `days_from_civil`, the inverse of
/// `record::civil_from_days`.)
fn days_from_civil(y: i64, m: u32, d: u32) -> Option<i64> {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let month_days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if d == 0 || d > month_days[m as usize - 1] {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// What one question to GitHub found.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Found {
    /// The newest published version (it may be the one already running).
    Latest { release: Release },
    /// GitHub has no release that is neither a draft nor a pre-release yet (it answered 404).
    NonePublished,
    /// GitHub answered, but said that this network has asked too often. GitHub allows 60
    /// questions an hour per IP address without logging in, and PCs that share one address
    /// share the limit (https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api).
    Limited { why: String },
    /// The question did not get an answer that could be read.
    Failed { why: String },
}

/// The last question, kept so that Liveperch asks at most once a day, also across restarts.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    pub at: WallTime,
    pub found: Found,
}

/// What the window shows about the last question.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    /// Never asked.
    NotYet,
    /// Nothing newer than the version running.
    UpToDate,
    /// A newer version. `major` is true when its major version is higher: the window then asks
    /// the person to read the release notes first.
    Newer { release: Release, major: bool },
    NonePublished,
    /// GitHub's limit of questions from this IP address had been reached: no answer.
    Limited,
    Failed { why: String },
}

/// What to show, given the last question and the version running now. Worked out each time,
/// because the person may have installed the new version since.
pub fn outcome(last: Option<&Looked>, current: &Version) -> Outcome {
    let Some(last) = last else { return Outcome::NotYet };
    match &last.found {
        Found::NonePublished => Outcome::NonePublished,
        Found::Limited { .. } => Outcome::Limited,
        Found::Failed { why } => Outcome::Failed { why: why.clone() },
        Found::Latest { release } => match Version::parse(&release.version) {
            Err(e) => Outcome::Failed { why: format!("the kept version {:?} could not be read: {e}", release.version) },
            Ok(latest) => match offer(current, &latest) {
                Offer::None => Outcome::UpToDate,
                Offer::Newer(_) => Outcome::Newer { release: release.clone(), major: false },
                Offer::MajorNewer(_) => Outcome::Newer { release: release.clone(), major: true },
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, page: &str) -> String {
        serde_json::json!({
            "tag_name": tag,
            "published_at": "2026-12-04T10:57:33Z",
            "html_url": page,
            "assets": [{ "name": "Liveperch-0.3.0.dmg" }, { "name": "Liveperch_0.3.0_x64-setup.exe" }],
            "body": "notes"
        })
        .to_string()
    }

    const PAGE: &str = "https://github.com/kajisho5/Liveperch/releases/tag/v0.3.0";

    #[test]
    fn a_release_is_read_with_the_installer_for_this_system() {
        let r = parse_latest(&answer("v0.3.0", PAGE), Os::Windows).unwrap();
        assert_eq!(r.version, "0.3.0");
        assert_eq!(r.published, WallTime(1_796_381_853_000));
        assert_eq!(r.page, PAGE);
        assert_eq!(r.file.as_deref(), Some("Liveperch_0.3.0_x64-setup.exe"));
        assert_eq!(parse_latest(&answer("0.3.0", PAGE), Os::Macos).unwrap().file.as_deref(), Some("Liveperch-0.3.0.dmg"));
        assert_eq!(parse_latest(&answer("v0.3.0", PAGE), Os::Other).unwrap().file, None);
    }

    #[test]
    fn an_answer_of_another_shape_is_an_error_never_nothing_newer() {
        assert!(parse_latest("{}", Os::Windows).is_err());
        assert!(parse_latest("not json", Os::Windows).is_err());
        assert!(parse_latest(&answer("latest", PAGE), Os::Windows).is_err());
        assert!(parse_latest(&answer("v0.4.0-beta.1", PAGE), Os::Windows).is_err(), "a test version");
        let mut no_date: serde_json::Value = serde_json::from_str(&answer("v0.3.0", PAGE)).unwrap();
        no_date["published_at"] = serde_json::Value::Null;
        assert!(parse_latest(&no_date.to_string(), Os::Windows).is_err());
    }

    #[test]
    fn a_page_elsewhere_is_refused() {
        for page in [
            "https://example.com/kajisho5/Liveperch/releases/tag/v0.3.0",
            "https://github.com/someone/Liveperch/releases/tag/v0.3.0",
            "https://github.com/kajisho5/Liveperch/releases/ tag",
            "http://github.com/kajisho5/Liveperch/releases/tag/v0.3.0",
        ] {
            assert!(parse_latest(&answer("v0.3.0", page), Os::Windows).is_err(), "{page}");
        }
    }

    #[test]
    fn only_githubs_form_of_time_is_read() {
        assert_eq!(utc_time("1970-01-01T00:00:00Z"), Some(WallTime(0)));
        assert_eq!(utc_time("2024-02-29T23:59:59Z"), Some(WallTime(1_709_251_199_000)));
        for bad in ["2025-02-29T00:00:00Z", "2026-13-01T00:00:00Z", "2026-12-04T24:00:00Z", "2026-12-04T10:57:33+09:00", "2026-12-04 10:57:33Z", "+026-12-04T10:57:33Z"] {
            assert_eq!(utc_time(bad), None, "{bad}");
        }
    }

    #[test]
    fn what_is_shown_follows_the_version_running_now() {
        let release = parse_latest(&answer("v0.3.0", PAGE), Os::Windows).unwrap();
        let latest = Looked { at: WallTime(0), found: Found::Latest { release: release.clone() } };
        let v = |s: &str| Version::parse(s).unwrap();
        assert_eq!(outcome(None, &v("0.2.0")), Outcome::NotYet);
        assert_eq!(outcome(Some(&latest), &v("0.2.0")), Outcome::Newer { release: release.clone(), major: false });
        assert_eq!(outcome(Some(&latest), &v("0.3.0")), Outcome::UpToDate, "installed since");
        let none = Looked { at: WallTime(0), found: Found::NonePublished };
        assert_eq!(outcome(Some(&none), &v("0.2.0")), Outcome::NonePublished);
        let limited = Looked { at: WallTime(0), found: Found::Limited { why: "limit".into() } };
        assert_eq!(outcome(Some(&limited), &v("0.2.0")), Outcome::Limited);
        let major = Looked { at: WallTime(0), found: Found::Latest { release: Release { version: "1.0.0".into(), ..release } } };
        assert!(matches!(outcome(Some(&major), &v("0.9.0")), Outcome::Newer { major: true, .. }));
    }
}
