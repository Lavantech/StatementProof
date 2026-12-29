use axum::http::StatusCode;

use crate::bank_files::BankFiles;
use crate::browser::Browser;
use crate::synthetic_statement::{csv_of, pdf_of};

#[tokio::test]
async fn checked_statements_are_recorded_and_the_others_wait() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files.write("home", "alone.pdf", pdf_of(1));
    let mut browser = Browser::signed_in(&files, "").await;
    let before = browser.get("/").await;
    assert!(before.has("1 checked and not recorded yet."));
    assert!(before.has("alone.pdf") && before.has("only AI can read"));

    let started = browser.post("/workspaces/home/process", "").await;

    assert_eq!(started.goes_to(), "/");
    let after = browser.home_when_done().await;
    assert!(!after.has("not recorded yet"));
    assert!(after.has("2 transactions, 2 not exported yet"));
    assert!(after.has("alone.pdf"));
    assert_eq!(after.links_to("/workspaces/home/statements/").len(), 1);
}

#[tokio::test]
async fn a_running_job_shows_its_progress() {
    let files = BankFiles::new(&["home"]);
    for month in 0..60 {
        files.write("home", &format!("{month}.csv"), csv_of(month));
    }
    let mut browser = Browser::signed_in(&files, "").await;

    for _ in 0..20 {
        browser.post("/workspaces/home/process", "").await;
        let home = browser.get("/").await;
        if home.has("Processing, ") {
            assert!(home.has(" of 60 done.") && !home.has(">Record<"));
            return;
        }
    }
    panic!("no page showed the running job");
}

#[tokio::test]
async fn an_empty_workspace_says_so() {
    let files = BankFiles::new(&["home"]);
    let mut browser = Browser::signed_in(&files, "").await;

    let home = browser.get("/").await;

    assert!(home.has("Nothing.") && home.has("Nothing yet."));
    assert!(!home.has(">Record<"));
    let unknown = browser.post("/workspaces/other/process", "").await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn text_from_a_file_is_shown_as_text() {
    let files = BankFiles::new(&["home"]);
    let hostile = "<img src=x onerror=approve()>";
    files.write(
        "home",
        "<b>.csv",
        csv_of(0).replace("SYNTHETIC CAFE", hostile),
    );
    files.write("home", "card.pdf", pdf_of(0));
    let mut browser = Browser::signed_in(&files, "").await;
    browser.post("/workspaces/home/process", "").await;
    browser.home_when_done().await;

    let page = browser.get("/workspaces/home/statements/0").await;

    assert!(page.has("&lt;img src=x onerror=approve()&gt;"));
    assert!(!page.has("<img"));
    files.write("home", "<i>.csv", csv_of(5));
    let home = browser.get("/").await;
    assert!(home.has("&lt;i&gt;.csv") && !home.has("<i>"));
}
