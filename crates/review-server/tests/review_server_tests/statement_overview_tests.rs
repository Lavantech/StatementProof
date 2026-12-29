use std::fs;
use std::os::unix::fs::symlink;

use axum::http::StatusCode;

use crate::bank_files::BankFiles;
use crate::browser::Browser;
use crate::full_disk::{accept_results, refuse_results};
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
async fn a_job_that_stopped_early_says_why_until_it_is_done() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let mut browser = Browser::signed_in(&files, "").await;
    refuse_results(&files, "home");
    browser.post("/workspaces/home/process", "").await;

    let home = browser.home_when_done().await;

    assert!(home.has("The last job stopped early."));
    assert!(home.has("The disk may be full."));
    accept_results(&files, "home");
    browser.post("/workspaces/home/process", "").await;
    let home = browser.home_when_done().await;
    assert!(!home.has("stopped early") && home.has("2 transactions"));
}

#[tokio::test]
async fn rows_and_files_that_no_statement_holds_are_listed() {
    let files = BankFiles::new(&["home"]);
    let february = csv_of(1);
    let (_, rows_of_february) = february.split_once('\n').unwrap();
    files.write("home", "two-months.csv", csv_of(0) + rows_of_february);
    files.write("home", "january.pdf", pdf_of(0));
    let elsewhere = files.folder("home", "state").join("elsewhere.csv");
    fs::write(&elsewhere, csv_of(2)).unwrap();
    symlink(
        &elsewhere,
        files.folder("home", "statements").join("link.csv"),
    )
    .unwrap();
    let mut browser = Browser::signed_in(&files, "").await;

    let home = browser.get("/").await;

    assert!(home.has("Left out") && home.has("two-months.csv"));
    assert!(home.has("No statement covers 2 rows from 2020-02-04 to 2020-02-16."));
    assert!(home.has("link.csv") && home.has("leads outside the statement folders"));
    files.write("home", "february.pdf", pdf_of(1));
    let home = browser.get("/").await;
    assert!(!home.has("two-months.csv") && home.has("link.csv"));
}

#[tokio::test]
async fn one_broken_workspace_does_not_hide_the_others() {
    let files = BankFiles::new(&["broken", "home"]);
    files.add_month("home", 0);
    let mut browser = Browser::signed_in(&files, &files.settings("broken", "")).await;
    let state = files.folder("broken", "state");
    fs::write(state.join("statementproof.sqlite"), "not a database").unwrap();

    let home = browser.get("/").await;

    assert_eq!(home.status, StatusCode::OK);
    assert!(home.has("The database of this workspace cannot be used."));
    assert!(home.has("1 checked and not recorded yet."));
}

#[tokio::test]
async fn an_empty_workspace_says_so() {
    let files = BankFiles::new(&["home"]);
    let mut browser = Browser::signed_in(&files, "").await;

    let home = browser.get("/").await;

    assert!(home.has("Nothing.") && home.has("Nothing yet."));
    assert!(!home.has("Left out"));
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
