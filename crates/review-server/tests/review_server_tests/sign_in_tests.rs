use std::time::{Duration, Instant};

use axum::http::{StatusCode, header};
use statementproof_review_server::ReviewOptions;
use tokio::runtime::Runtime;

use crate::bank_files::BankFiles;
use crate::browser::{Browser, PASSWORD};
use crate::synthetic_statement::csv_of;

const A_MOMENT: Duration = Duration::from_millis(100);
const A_FEW_SECONDS: Duration = Duration::from_secs(2);
const BEFORE_THE_ANSWER: Duration = Duration::from_millis(5);
const PAUSE: Duration = Duration::from_secs(1);

fn one_month() -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files
}

fn with_options(files: &BankFiles, options: ReviewOptions) -> Browser {
    Browser::with_options(files, "", options)
}

#[tokio::test]
async fn nothing_is_shown_or_done_without_a_sign_in() {
    let files = one_month();
    files.write("home", "alone.csv", csv_of(1));
    let mut owner = Browser::signed_in(&files, "").await;
    let item = owner.get("/").await.links_to("/workspaces/home/items/")[0].clone();
    let mut stranger = Browser::new(&files, "");

    for path in ["/", &item, "/workspaces/home/statements/0", "/nothing"] {
        let page = stranger.get(path).await;
        assert!(!page.has("alone.csv") && !page.has("SYNTHETIC"), "{path}");
        if path != "/nothing" {
            assert_eq!(page.goes_to(), "/sign-in", "{path}");
        }
    }
    for path in [
        &item,
        "/sign-out",
        "/workspaces/home/process",
        "/workspaces/home/statements/0",
    ] {
        let page = stranger.post(path, "revision=1").await;
        assert_eq!(page.goes_to(), "/sign-in", "{path}");
    }
    assert!(owner.get("/").await.has("Nothing yet."));
}

#[tokio::test]
async fn only_the_password_opens_the_page() {
    let files = one_month();
    let mut browser = Browser::new(&files, "");
    assert!(browser.get("/sign-in").await.has("type=\"password\""));

    let refused = browser.sign_in("another synthetic password").await;

    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    assert!(refused.has("That is not the password."));
    assert_eq!(browser.get("/").await.goes_to(), "/sign-in");
    assert_eq!(browser.sign_in(PASSWORD).await.goes_to(), "/");
    assert!(browser.get("/").await.has("Your statements"));
}

#[tokio::test]
async fn a_sign_in_expires() {
    let files = one_month();
    let mut browser = with_options(
        &files,
        ReviewOptions {
            signed_in_for: A_MOMENT,
            ..ReviewOptions::default()
        },
    );
    browser.sign_in(PASSWORD).await;
    let cookie = browser.cookie.clone();
    tokio::time::sleep(A_MOMENT * 2).await;

    browser.cookie = cookie;

    let page = browser.post("/workspaces/home/process", "").await;
    assert_eq!(page.goes_to(), "/sign-in");
}

#[tokio::test]
async fn a_session_in_use_goes_on() {
    let files = one_month();
    let mut browser = with_options(
        &files,
        ReviewOptions {
            signed_in_for: A_FEW_SECONDS,
            ..ReviewOptions::default()
        },
    );
    browser.sign_in(PASSWORD).await;
    let started = Instant::now();

    while started.elapsed() < A_FEW_SECONDS * 2 {
        assert_eq!(browser.get("/").await.status, StatusCode::OK);
        tokio::time::sleep(A_MOMENT).await;
    }
}

#[tokio::test]
async fn signing_out_ends_the_session_on_the_server() {
    let files = one_month();
    let mut browser = Browser::signed_in(&files, "").await;
    let cookie = browser.cookie.clone();

    assert_eq!(browser.post("/sign-out", "").await.goes_to(), "/sign-in");

    browser.cookie = cookie;
    assert_eq!(browser.get("/").await.goes_to(), "/sign-in");
}

#[tokio::test]
async fn an_invented_session_is_not_signed_in() {
    let files = one_month();
    let mut browser = Browser::new(&files, "");

    browser.cookie = Some("statementproof_review=AAAAAAAAAAAAAAAAAAAAAA".to_owned());

    assert_eq!(browser.get("/").await.goes_to(), "/sign-in");
}

#[tokio::test]
async fn an_invented_session_is_never_stored() {
    let files = one_month();
    let mut browser = Browser::new(&files, "");

    for path in ["/sign-in", "/style.css", "/nothing"] {
        browser.cookie = Some("statementproof_review=AAAAAAAAAAAAAAAAAAAAAA".to_owned());
        let page = browser.get(path).await;
        assert!(!page.headers.contains_key(header::SET_COOKIE), "{path}");
    }
}

#[tokio::test]
async fn a_page_that_is_still_loading_does_not_undo_a_sign_out() {
    let files = one_month();
    let mut browser = Browser::signed_in(&files, "").await;
    let mut other_tab = browser.clone();
    let cookie = browser.cookie.clone();

    let (loaded, signed_out) = tokio::join!(browser.get("/"), other_tab.post("/sign-out", ""));

    assert!(loaded.has("Your statements"));
    assert_eq!(signed_out.goes_to(), "/sign-in");
    browser.cookie = cookie;
    assert_eq!(browser.get("/").await.goes_to(), "/sign-in");
}

#[tokio::test]
async fn each_sign_in_gets_a_new_session() {
    let files = one_month();
    let mut browser = Browser::signed_in(&files, "").await;
    let first = browser.cookie.clone();

    browser.sign_in(PASSWORD).await;

    assert_ne!(browser.cookie, first);
    browser.cookie = first;
    assert_eq!(browser.get("/").await.goes_to(), "/sign-in");
}

#[tokio::test]
async fn guessing_is_paused_after_five_wrong_passwords() {
    let files = one_month();
    let mut browser = with_options(
        &files,
        ReviewOptions {
            pause_after_wrong_passwords: PAUSE,
            ..ReviewOptions::default()
        },
    );
    for _ in 0..4 {
        browser.sign_in("wrong").await;
    }
    assert_eq!(browser.sign_in(PASSWORD).await.goes_to(), "/");
    for _ in 0..5 {
        let refused = browser.sign_in("wrong").await;
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    }

    let paused = browser.sign_in(PASSWORD).await;

    assert_eq!(paused.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(paused.has("Too many wrong passwords."));
    tokio::time::sleep(PAUSE).await;
    let refused = browser.sign_in("wrong").await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    assert_eq!(browser.sign_in(PASSWORD).await.goes_to(), "/");
}

#[test]
fn a_guess_counts_when_the_browser_hangs_up() {
    let files = one_month();
    let mut browser = with_options(&files, ReviewOptions::default());

    for _ in 0..5 {
        let until_the_check_is_done = Runtime::new().unwrap();
        until_the_check_is_done.block_on(async {
            let hang_up = tokio::time::sleep(BEFORE_THE_ANSWER);
            tokio::select! {
                biased;
                _ = browser.sign_in("wrong") => {}
                () = hang_up => {}
            }
        });
    }

    let paused = Runtime::new().unwrap().block_on(browser.sign_in(PASSWORD));
    assert_eq!(paused.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn another_site_cannot_use_the_session() {
    let files = one_month();
    let mut browser = Browser::signed_in(&files, "").await;

    for path in ["/workspaces/home/process", "/sign-out", "/sign-in"] {
        let page = browser.post_from_another_site(path, "password=x").await;
        assert_eq!(page.status, StatusCode::FORBIDDEN, "{path}");
    }

    assert!(browser.get("/").await.has("Nothing yet."));
}

#[tokio::test]
async fn every_answer_tells_the_browser_to_keep_and_run_nothing() {
    let files = one_month();
    let mut browser = Browser::new(&files, "");
    let signed_in = browser.sign_in(PASSWORD).await;
    let cookie = signed_in.header(header::SET_COOKIE).to_owned();

    for attribute in ["HttpOnly", "SameSite=Strict", "Max-Age=900"] {
        assert!(cookie.contains(attribute), "{attribute}");
    }
    for path in ["/", "/sign-in", "/style.css", "/nothing"] {
        let page = browser.get(path).await;
        assert_eq!(page.header(header::CACHE_CONTROL), "no-store", "{path}");
        assert_eq!(page.header(header::X_FRAME_OPTIONS), "DENY");
        assert_eq!(page.header(header::X_CONTENT_TYPE_OPTIONS), "nosniff");
        assert_eq!(page.header(header::REFERRER_POLICY), "same-origin");
        let policy = page.header(header::CONTENT_SECURITY_POLICY);
        assert!(policy.starts_with("default-src 'none'; style-src 'self'; form-action 'self'"));
        assert!(!page.has("<script"));
    }
    let style = browser.get("/style.css").await;
    assert_eq!(style.header(header::CONTENT_TYPE), "text/css");
}
