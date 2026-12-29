use axum::http::StatusCode;

use crate::bank_files::BankFiles;
use crate::browser::Browser;

const LIST: &str = "categories = [\"Food\", \"Fun & games\"]";
const STATEMENT: &str = "/workspaces/home/statements/0";
const NAME: &str = "statement=CAD+••••+1234,+2020-01-01+to+2020-01-28&revision=1";

async fn recorded(files: &BankFiles, settings: &str) -> Browser {
    files.add_month("home", 0);
    let mut browser = Browser::signed_in(files, settings).await;
    browser.post("/workspaces/home/process", "").await;
    browser.home_when_done().await;
    browser
}

#[tokio::test]
async fn a_transaction_is_unknown_until_the_owner_chooses() {
    let files = BankFiles::new(&["home"]);
    let mut browser = recorded(&files, LIST).await;
    let page = browser.get(STATEMENT).await;
    assert_eq!(page.text.matches("<option value=\"\">Unknown").count(), 2);
    assert!(!page.has(" selected"));

    let form = format!("{NAME}&category-0=&category-1=Fun+%26+games");
    assert_eq!(browser.post(STATEMENT, &form).await.goes_to(), STATEMENT);

    let page = browser.get(STATEMENT).await;
    assert_eq!(page.text.matches(" selected").count(), 1);
    assert!(page.has("value=\"Fun &amp; games\" selected"));
    let form = format!("{NAME}&category-1=");
    browser.post(STATEMENT, &form).await;
    assert!(!browser.get(STATEMENT).await.has(" selected"));
}

#[tokio::test]
async fn only_the_owners_own_categories_are_accepted() {
    let files = BankFiles::new(&["home"]);
    let mut browser = recorded(&files, LIST).await;

    for form in ["category-0=Travel", "category-0=Unknown"] {
        let page = browser.post(STATEMENT, &format!("{NAME}&{form}")).await;
        assert_eq!(page.status, StatusCode::CONFLICT, "{form}");
    }
    for (form, status) in [
        ("category-9=Food", StatusCode::CONFLICT),
        ("category-x=Food", StatusCode::NOT_FOUND),
    ] {
        let page = browser.post(STATEMENT, &format!("{NAME}&{form}")).await;
        assert_eq!(page.status, status, "{form}");
    }

    assert!(!browser.get(STATEMENT).await.has(" selected"));
}

#[tokio::test]
async fn categories_for_another_statement_or_revision_are_refused() {
    let files = BankFiles::new(&["home"]);
    let mut browser = recorded(&files, LIST).await;

    for name in [
        NAME.replace("revision=1", "revision=2"),
        NAME.replace("1234", "9876"),
        String::new(),
    ] {
        let page = browser
            .post(STATEMENT, &format!("{name}&category-0=Food"))
            .await;
        assert_eq!(page.status, StatusCode::CONFLICT);
    }
    let missing = browser.get("/workspaces/home/statements/1").await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn without_a_list_there_is_nothing_to_choose() {
    let files = BankFiles::new(&["home"]);
    let mut browser = recorded(&files, "").await;

    let page = browser.get(STATEMENT).await;

    assert!(page.has("SYNTHETIC SHOP") && page.has("-615.50"));
    assert!(page.has("Opening balance 80.00, closing balance 699.75"));
    assert!(!page.has("<select") && !page.has("Save categories"));
}
