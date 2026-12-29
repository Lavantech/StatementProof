use crate::bank_files::BankFiles;
use crate::browser::Browser;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::pdf::statement_pdf;
use crate::synthetic_statement::pdf_of;

const ITEMS: &str = "/workspaces/home/items/";
const WITHOUT_CLOSING_BALANCE: &str = "\
Statement period: Jan 1, 2020 – Jan 28, 2020
Account number: **** **** **** 1234
Previous balance|Minimum payment
$80.00|$10.00
Trans date|Post date|Description|Amount (CAD)
Jan 3|Jan 4|SYNTHETIC CAFE|$4.25
Jan 15|Jan 16|SYNTHETIC SHOP|$615.50";

fn alone(pdf: Vec<u8>) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", "alone.pdf", pdf);
    files
}

#[tokio::test]
async fn a_pdf_alone_is_read_from_the_home_page() {
    let files = alone(pdf_of(0));
    let ollama = FakeOllama::start(Mood::Right);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;
    let home = browser.get("/").await;
    assert!(home.has("1 not read by AI yet.") && home.has(">Read with AI<"));
    assert!(!home.has("not recorded yet"));

    browser.post("/workspaces/home/process", "").await;

    let home = browser.home_when_done().await;
    assert!(home.has("2 transactions, 2 not exported yet"));
    assert!(!home.has("with AI<"));
    assert_eq!(ollama.questions_asked(), 1);
}

#[tokio::test]
async fn one_button_records_and_reads_when_both_wait() {
    let files = alone(pdf_of(0));
    files.add_month("home", 1);
    let ollama = FakeOllama::start(Mood::Right);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;

    let home = browser.get("/").await;

    assert!(home.has("1 checked and not recorded yet.") && home.has("1 not read by AI yet."));
    assert!(home.has(">Record and read with AI<"));
}

#[tokio::test]
async fn an_outage_is_explained_and_can_be_tried_again() {
    let files = alone(pdf_of(0));
    let ollama = FakeOllama::start(Mood::Busy);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;
    browser.post("/workspaces/home/process", "").await;
    let home = browser.home_when_done().await;
    assert!(home.has("could not be reached or was too busy"));
    let item = home.links_to(ITEMS).remove(0);
    let page = browser.get(&item).await;
    assert!(page.has(">Read with AI<") && !page.has("Values of the statement"));

    ollama.set(Mood::Right);
    let started = browser.post(&format!("{item}/read-again"), "").await;

    assert_eq!(started.goes_to(), "/");
    let home = browser.home_when_done().await;
    assert!(home.has("2 transactions, 2 not exported yet"));
}

#[tokio::test]
async fn an_answer_that_is_not_on_the_page_is_explained() {
    let files = alone(pdf_of(0));
    let ollama = FakeOllama::start(Mood::Invents);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;

    browser.post("/workspaces/home/process", "").await;

    let home = browser.home_when_done().await;
    assert!(home.has("gave an answer that does not fit the file"));
    assert!(home.has(">Read with AI<"));
}

#[tokio::test]
async fn a_transaction_the_ai_left_out_is_shown_and_read_again() {
    let files = alone(pdf_of(0));
    let ollama = FakeOllama::start(Mood::LeavesOneOut);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;
    browser.post("/workspaces/home/process", "").await;
    let item = browser.home_when_done().await.links_to(ITEMS).remove(0);

    let page = browser.get(&item).await;

    assert!(page.has("The PDF shows a transaction that AI left out."));
    assert!(page.has("PDF page 1") && page.has(">615.50<"));
    assert!(page.has("Values of the statement") && page.has("699.75, on page 1"));
    assert!(page.has(">Read again with AI<") && !page.has("Check and save"));
    ollama.set(Mood::Right);
    browser.post(&format!("{item}/read-again"), "").await;
    let home = browser.home_when_done().await;
    assert!(home.has("2 transactions, 2 not exported yet"));
    let page = browser.get(&item).await;
    assert!(page.has("Nothing is open here.") && !page.has("with AI<"));
}

#[tokio::test]
async fn a_value_the_pdf_lacks_is_asked_after_the_reading() {
    let files = alone(statement_pdf(&[WITHOUT_CLOSING_BALANCE]));
    let ollama = FakeOllama::start(Mood::Right);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;
    browser.post("/workspaces/home/process", "").await;
    let item = browser.home_when_done().await.links_to(ITEMS).remove(0);
    assert!(browser.get(&item).await.has("Check and save"));
    let wrong = browser.post(&item, "revision=1&closing_balance=1.00").await;
    assert!(wrong.has("do not add up"));

    let saved = browser
        .post(&item, "revision=1&closing_balance=699.75")
        .await;

    assert_eq!(saved.goes_to(), "/");
    let home = browser.home_when_done().await;
    assert!(home.has("2 transactions, 2 not exported yet"));
    assert_eq!(ollama.questions_asked(), 1);
}

#[tokio::test]
async fn a_row_with_an_unclear_date_is_named_as_read_by_ai() {
    let unclear = "\
Statement period: Jan 1, 2020 – Jan 28, 2020
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$80.00|$84.25|$10.00
Trans date|Post date|Description|Amount (CAD)
Jan 3|soon|SYNTHETIC CAFE|$4.25";
    let files = alone(statement_pdf(&[unclear]));
    let ollama = FakeOllama::start(Mood::Right);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;
    browser.post("/workspaces/home/process", "").await;
    let item = browser.home_when_done().await.links_to(ITEMS).remove(0);

    let page = browser.get(&item).await;

    assert!(page.has("The date or the amount of a transaction read by AI is not clear."));
    assert!(page.has("Read by AI, number 1") && page.has("This row cannot be read."));
}

#[tokio::test]
async fn no_page_offers_ai_when_none_is_chosen() {
    let files = alone(pdf_of(0));
    files.add_month("home", 1);
    let mut browser = Browser::signed_in(&files, "").await;
    let home = browser.get("/").await;
    let item = home.links_to(ITEMS).remove(0);

    assert!(home.has(">Record<") && !home.has("with AI<"));
    let page = browser.get(&item).await;
    assert!(!page.has("with AI<") && !page.has("Values of the statement"));
    let again = browser.post(&format!("{item}/read-again"), "").await;
    assert_eq!(again.goes_to(), "/");
    let unknown = browser
        .post(&format!("{ITEMS}unknown/read-again"), "")
        .await;
    assert_eq!(unknown.status, axum::http::StatusCode::NOT_FOUND);
}
