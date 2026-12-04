//! Asks the real GitHub once, as the app does. Runs only when LIVEPERCH_REAL_RELEASE is set (the
//! build checks on Windows and macOS set it), because it uses the network.

use liveperch_client::github::ask_latest;
use liveperch_core::release::{Found, Os, PAGE_PREFIX};

#[tokio::test]
async fn github_answers_the_question_about_the_latest_release() {
    if std::env::var("LIVEPERCH_REAL_RELEASE").is_err() {
        println!("skipped: LIVEPERCH_REAL_RELEASE is not set");
        return;
    }
    let found = ask_latest(Os::this()).await;
    println!("found: {found:?}");
    match found {
        Found::Latest { release } => {
            assert!(release.page.starts_with(PAGE_PREFIX));
            if Os::this() != Os::Other {
                assert!(release.file.is_some(), "the release has an installer for this system");
            }
        }
        // While every release is still a pre-release, GitHub answers 404.
        Found::NonePublished => {}
        // GitHub's machines share IP addresses, so the limit of 60 questions an hour can be used
        // up by others. GitHub still answered over the system's TLS, which is what this checks.
        Found::Limited { why } => println!("::warning title=GitHub's limit::the release answer was not read this time: {why}"),
        Found::Failed { why } => panic!("the question failed: {why}"),
    }
}
