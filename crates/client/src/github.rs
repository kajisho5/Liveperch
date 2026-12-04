//! The one question to GitHub: is there a newer Liveperch? (issue #19, docs/design.ja.md 14.10;
//! as kajisho5/Livecanary's `release::ask`, its chapter 22.)
//!
//! - Only the core's fixed address ([`LATEST_URL`]) is asked, only with `GET`, and only over
//!   `https://`. Nothing about this PC is sent: the request carries `User-Agent: Liveperch`
//!   without the version, and GitHub's two headers for its REST API.
//! - No redirects are followed, and no update is downloaded.
//! - The system's own TLS is used (SChannel on Windows, Security on macOS) with the system's
//!   certificates, as a browser on this PC would use.
//! - Whether it may ask now is the core's decision (`update::may_look`); this only asks.

use liveperch_core::release::{parse_latest, Found, Os, LATEST_URL, USER_AGENT};
use std::time::Duration;

/// How long one question may take before it counts as failed.
pub const TIMEOUT: Duration = Duration::from_secs(20);
/// The most of GitHub's answer that is read.
const MOST: usize = 1024 * 1024;

/// Asks GitHub once and reads the answer. Never says "nothing newer" for an answer it could not
/// read.
pub async fn ask_latest(os: Os) -> Found {
    let client = match reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .user_agent(USER_AGENT)
        .build()
    {
        Ok(client) => client,
        Err(e) => return Found::Failed { why: format!("could not set up the question: {e}") },
    };
    let answer = client
        .get(LATEST_URL)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await;
    let mut reply = match answer {
        Ok(reply) => reply,
        Err(e) => return Found::Failed { why: format!("could not reach GitHub: {}", reason(&e)) },
    };
    let code = reply.status().as_u16();
    let header = |name: &str| reply.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    let limited = header("x-ratelimit-remaining").as_deref() == Some("0") || header("retry-after").is_some();
    match code {
        200 => {
            let mut body = Vec::new();
            loop {
                match reply.chunk().await {
                    Ok(Some(part)) if body.len() + part.len() <= MOST => body.extend_from_slice(&part),
                    Ok(Some(_)) => return Found::Failed { why: "GitHub's answer was longer than expected".into() },
                    Ok(None) => break,
                    Err(e) => return Found::Failed { why: format!("GitHub's answer could not be read: {}", reason(&e)) },
                }
            }
            match String::from_utf8(body).map_err(|e| format!("GitHub's answer is not text: {e}")).and_then(|text| parse_latest(&text, os)) {
                Ok(release) => Found::Latest { release },
                Err(why) => Found::Failed { why },
            }
        }
        // GitHub answers 404 while every release is a draft or a pre-release.
        404 => Found::NonePublished,
        // GitHub's limit: 403 or 429 with no questions remaining, or with a time to wait
        // (https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api).
        403 | 429 if limited => Found::Limited { why: format!("GitHub's limit of questions for this network was reached (HTTP {code})") },
        _ => Found::Failed { why: format!("GitHub answered HTTP {code}") },
    }
}

/// The error with the system's reason, which reqwest keeps underneath its own text.
fn reason(e: &reqwest::Error) -> String {
    let mut text = e.to_string();
    let mut source = std::error::Error::source(e);
    while let Some(s) = source {
        text = format!("{text}: {s}");
        source = s.source();
    }
    text
}
