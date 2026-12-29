use crate::bank_files::BankFiles;
use crate::browser::{Browser, Page};
use crate::fake_ollama::{FakeOllama, Mood, with_unknown_names};
use crate::synthetic_statement::{csv_of, pdf_of};

const ITEMS: &str = "/workspaces/home/items/";
const RIGHT: [&str; 5] = [
    "transaction_date",
    "posting_date",
    "description",
    "debit",
    "credit",
];

fn unknown_csv(name: &str, month: usize) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", name, with_unknown_names(&csv_of(month)));
    files
}

fn with_pdf() -> BankFiles {
    let files = unknown_csv("a.csv", 0);
    files.write("home", "b.pdf", pdf_of(0));
    files
}

fn choices(revision: u32, fields: &[&str]) -> String {
    let columns = fields.iter().enumerate();
    let columns: Vec<String> = columns
        .map(|(position, field)| format!("&column-{position}={field}"))
        .collect();
    format!("revision={revision}{}", columns.concat())
}

fn chosen(page: &Page) -> Vec<&str> {
    page.text
        .split("<select name=\"column-")
        .skip(1)
        .map(|choice| {
            let (before, _) = choice.split_once(" selected>").unwrap();
            let (_, value) = before.rsplit_once("value=\"").unwrap();
            value.trim_end_matches('"')
        })
        .collect()
}

async fn first_item(browser: &mut Browser) -> String {
    browser.home_when_done().await.links_to(ITEMS).remove(0)
}

#[tokio::test]
async fn unknown_columns_are_matched_by_hand_without_ai() {
    let files = with_pdf();
    let mut browser = Browser::signed_in(&files, "").await;
    let home = browser.get("/").await;
    assert!(home.has("a way StatementProof does not know"));
    assert!(home.has("it may be the CSV of this PDF"));
    assert!(!home.has("with AI<"));
    let item = first_item(&mut browser).await;

    let page = browser.get(&item).await;
    assert!(page.has("which column holds the date, the description, the amount."));
    assert!(page.has("<th scope=\"row\">Omschrijving</th><td>SYNTHETIC CAFE</td>"));
    assert!(page.has("aria-label=\"What Boekdatum holds\""));
    assert_eq!(chosen(&page), ["not_used"; 5]);
    for field in [
        "Transaction ID of the bank",
        "Transaction date",
        "Posting date",
        "Description",
        "Type of transaction",
        "Amount",
        "Debit, what you spent",
        "Credit, what was paid back",
        "Currency",
    ] {
        assert!(page.has(&format!(">{field}</option>")), "{field}");
    }
    assert!(page.has("Check and save") && !page.has("Values of the statement"));
    assert!(!page.has("Answer again"));

    let saved = browser.post(&item, &choices(1, &RIGHT)).await;

    assert_eq!(saved.goes_to(), "/");
    let home = browser.home_when_done().await;
    assert!(home.has("2 transactions, 2 not exported yet"));
    assert!(home.links_to(ITEMS).is_empty());
}

#[tokio::test]
async fn a_match_the_ai_proposed_is_only_used_after_the_owner_confirms_it() {
    let files = with_pdf();
    let ollama = FakeOllama::start(Mood::Right);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;
    let home = browser.get("/").await;
    assert!(home.has("1 not read by AI yet.") && home.has(">Read with AI<"));
    browser.post("/workspaces/home/process", "").await;
    let home = browser.home_when_done().await;
    assert!(home.has("Nothing yet.") && !home.has("with AI<"));
    let item = first_item(&mut browser).await;

    let page = browser.get(&item).await;
    assert_eq!(chosen(&page), RIGHT);
    assert!(page.has("is only a suggestion"));
    browser.post(&item, &choices(1, &RIGHT)).await;

    let home = browser.home_when_done().await;
    assert!(home.has("2 transactions, 2 not exported yet"));
    assert_eq!(ollama.questions_asked(), 1);
}

#[tokio::test]
async fn a_partial_match_leaves_the_rest_to_the_owner() {
    let files = with_pdf();
    let ollama = FakeOllama::start(Mood::LeavesOneOut);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;
    browser.post("/workspaces/home/process", "").await;
    let item = first_item(&mut browser).await;
    let mut partial = RIGHT;
    partial[2] = "not_used";
    assert_eq!(chosen(&browser.get(&item).await), partial);

    let refused = browser.post(&item, &choices(1, &partial)).await;

    assert!(refused.has("Nothing was saved."));
    assert!(refused.has("a way StatementProof does not know"));
    assert_eq!(chosen(&refused), partial);
    let saved = browser.post(&item, &choices(1, &RIGHT)).await;
    assert_eq!(saved.goes_to(), "/");
}

#[tokio::test]
async fn an_outage_leaves_the_match_to_the_owner() {
    let files = with_pdf();
    let ollama = FakeOllama::start(Mood::Busy);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;
    browser.post("/workspaces/home/process", "").await;
    let home = browser.home_when_done().await;
    assert!(home.has("could not be reached or was too busy"));
    assert!(home.has(">Read with AI<"));
    let item = first_item(&mut browser).await;

    let saved = browser.post(&item, &choices(1, &RIGHT)).await;

    assert_eq!(saved.goes_to(), "/");
    let home = browser.home_when_done().await;
    assert!(home.has("2 transactions, 2 not exported yet"));
}

#[tokio::test]
async fn an_answer_that_is_no_match_is_explained() {
    let files = unknown_csv("a.csv", 0);
    let ollama = FakeOllama::start(Mood::Invents);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;

    browser.post("/workspaces/home/process", "").await;

    let home = browser.home_when_done().await;
    assert!(home.has("The AI model gave an answer that does not fit the file."));
    assert!(home.has("Choose what each column holds."));
}

#[tokio::test]
async fn a_wrong_match_is_blocked_and_can_be_taken_back() {
    let files = with_pdf();
    let mut browser = Browser::signed_in(&files, "").await;
    let item = first_item(&mut browser).await;
    let unreadable = [
        "description",
        "posting_date",
        "transaction_date",
        "debit",
        "credit",
    ];
    let page = browser.post(&item, &choices(1, &unreadable)).await;
    assert!(page.has("A row of the CSV cannot be read as a transaction."));
    assert_eq!(chosen(&page), unreadable);

    let swapped = [
        "transaction_date",
        "posting_date",
        "description",
        "credit",
        "debit",
    ];
    let saved = browser.post(&item, &choices(1, &swapped)).await;
    assert_eq!(saved.goes_to(), "/");
    let home = browser.home_when_done().await;
    assert!(home.has("do not add up") || home.has("does not show"));
    assert!(home.has("Nothing yet."));

    let item = first_item(&mut browser).await;
    let page = browser.get(&item).await;
    assert!(page.has(">Answer again<"));
    let taken_back = browser.post(&format!("{item}/answer-again"), "").await;
    assert_eq!(taken_back.goes_to(), "/");
    let item = first_item(&mut browser).await;
    assert_eq!(chosen(&browser.get(&item).await), ["not_used"; 5]);
    browser.post(&item, &choices(3, &RIGHT)).await;
    let home = browser.home_when_done().await;
    assert!(home.has("2 transactions, 2 not exported yet"));
}

#[tokio::test]
async fn the_next_file_with_the_same_names_suggests_the_confirmed_match() {
    let files = with_pdf();
    let ollama = FakeOllama::start(Mood::Busy);
    let mut browser = Browser::signed_in(&files, &ollama.settings()).await;
    let item = first_item(&mut browser).await;
    browser.post(&item, &choices(1, &RIGHT)).await;
    browser.home_when_done().await;
    files.write("home", "c.csv", with_unknown_names(&csv_of(1)));
    files.write("home", "d.pdf", pdf_of(1));

    let home = browser.get("/").await;

    assert!(home.has("a way StatementProof does not know") && !home.has("with AI<"));
    let item = first_item(&mut browser).await;
    assert_eq!(chosen(&browser.get(&item).await), RIGHT);
    let saved = browser.post(&item, &choices(1, &RIGHT)).await;
    assert_eq!(saved.goes_to(), "/");
}

#[tokio::test]
async fn a_choice_that_is_not_on_the_list_is_refused() {
    let files = unknown_csv("a.csv", 0);
    let mut browser = Browser::signed_in(&files, "").await;
    let item = first_item(&mut browser).await;

    for form in [
        choices(
            1,
            &["transaction_date", "posting_date", "description", "debit"],
        ),
        choices(
            1,
            &["transaction_date", "", "description", "debit", "credit"],
        ),
        choices(
            1,
            &[
                "transaction_date",
                "balance",
                "description",
                "debit",
                "credit",
            ],
        ),
    ] {
        let page = browser.post(&item, &form).await;
        assert!(page.has("Nothing was saved. Choose what each column holds."));
    }
    let twice = [
        "transaction_date",
        "description",
        "description",
        "debit",
        "credit",
    ];
    let page = browser.post(&item, &choices(1, &twice)).await;
    assert!(page.has("Nothing was saved. Two columns cannot hold the same"));
    let page = browser.post(&item, "revision=1").await;
    assert!(page.has("because you changed nothing"));
    let page = browser.post(&item, &choices(1, &["not_used"; 5])).await;
    assert!(page.has("a way StatementProof does not know"));
    assert!(!page.has("Nothing was saved. Choose what each column holds."));
}
