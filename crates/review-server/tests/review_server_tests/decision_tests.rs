use axum::http::StatusCode;

use crate::bank_files::BankFiles;
use crate::browser::{Browser, Page};
use crate::pdf::statement_pdf;
use crate::synthetic_statement::{csv_of, pdf_of};

const RIGHT_VALUES: &str = "account=1234&first_day=2020-01-01&last_day=2020-01-28\
    &opening_balance=80.00&closing_balance=699.75";
const STATEMENT: &str = "\
Statement period: Jan 1, 2020 – Jan 28, 2020
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$80.00|$699.75|$10.00
Trans date|Post date|Description|Amount (CAD)
Jan 3|Jan 4|SYNTHETIC CAFE|$4.25
Jan 15|Jan 16|SYNTHETIC SHOP|$615.50";

struct Waiting {
    browser: Browser,
    item: String,
}

impl Waiting {
    async fn new(files: &BankFiles) -> Self {
        let mut browser = Browser::signed_in(files, "").await;
        let home = browser.get("/").await;
        let items = home.links_to("/workspaces/home/items/");
        assert_eq!(items.len(), 1);
        let item = items[0].clone();
        Self { browser, item }
    }

    async fn open(&mut self) -> Page {
        let page = self.browser.get(&self.item).await;
        assert_eq!(page.status, StatusCode::OK);
        page
    }

    async fn save(&mut self, form: &str) -> Page {
        self.browser.post(&self.item, form).await
    }

    async fn refuse(&mut self, form: &str) -> Page {
        let page = self.save(form).await;
        assert_eq!(page.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(page.has("Nothing was saved"));
        page
    }

    async fn is_recorded(&mut self) -> bool {
        let home = self.browser.home_when_done().await;
        home.has("CAD •••• 1234, 2020-01-01 to 2020-01-28")
    }
}

fn csv_alone(csv: &str) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", "alone.csv", csv);
    files
}

fn pair(csv: &str, pdf: &[&str]) -> BankFiles {
    let files = csv_alone(csv);
    files.write("home", "alone.pdf", statement_pdf(pdf));
    files
}

#[tokio::test]
async fn a_csv_without_a_pdf_is_recorded_after_the_owner_copies_the_values() {
    let files = csv_alone(&csv_of(0));
    let mut waiting = Waiting::new(&files).await;
    let page = waiting.open().await;
    assert!(page.has("There is no PDF to check this CSV."));
    assert!(page.has("StatementProof records nothing from these files until this is resolved."));

    let saved = waiting.save(&format!("revision=1&{RIGHT_VALUES}")).await;

    assert_eq!(saved.goes_to(), "/");
    assert!(waiting.is_recorded().await);
    let page = waiting.open().await;
    assert!(page.has("Nothing is open here."));
    assert!(page.has("699.75, confirmed by you"));
    assert!(page.has("2020-01-28, confirmed by you"));
    assert!(!page.has("Check and save"));
}

#[tokio::test]
async fn values_that_fail_the_check_are_not_saved_and_stay_typed() {
    let files = csv_alone(&csv_of(0));
    let mut waiting = Waiting::new(&files).await;

    let wrong = RIGHT_VALUES.replace("699.75", "699.57");
    let page = waiting.refuse(&format!("revision=1&{wrong}")).await;

    assert!(page.has("do not add up"));
    assert!(page.has("value=\"699.57\""));
    assert!(page.has("value=\"2020-01-28\""));
    assert!(!waiting.is_recorded().await);
    assert!(!waiting.open().await.has("confirmed by you"));
}

#[tokio::test]
async fn a_decision_on_an_outdated_revision_is_refused() {
    let files = csv_alone(&csv_of(0));
    let mut waiting = Waiting::new(&files).await;
    let form = format!("revision=1&{RIGHT_VALUES}");
    assert_eq!(waiting.save(&form).await.goes_to(), "/");

    let late = waiting.save(&form).await;

    assert_eq!(late.status, StatusCode::CONFLICT);
    assert!(late.has("Something changed since you opened the page"));
}

#[tokio::test]
async fn a_decision_never_reaches_files_that_changed() {
    let files = csv_alone(&csv_of(0));
    let mut waiting = Waiting::new(&files).await;
    files.write("home", "alone.csv", csv_of(0).replace("4.25", "4.26"));

    let late = waiting.save(&format!("revision=1&{RIGHT_VALUES}")).await;

    assert_eq!(late.status, StatusCode::NOT_FOUND);
    for unknown in ["not-a-fingerprint", &"ab".repeat(32)] {
        let path = format!("/workspaces/home/items/{unknown}");
        let page = waiting.browser.get(&path).await;
        assert_eq!(page.status, StatusCode::NOT_FOUND);
    }
    let elsewhere = waiting.item.replace("home", "business");
    let page = waiting.browser.get(&elsewhere).await;
    assert_eq!(page.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_answer_that_cannot_be_read_names_what_to_write() {
    let files = csv_alone(&csv_of(0));
    let mut waiting = Waiting::new(&files).await;
    for (form, reason) in [
        ("account=123", "Write the last four digits"),
        ("account=12345", "Write the last four digits"),
        ("account=12a4", "Write the last four digits"),
        ("first_day=2020-01-01", "needs a first and a last day"),
        (
            "first_day=2020-01-28&last_day=2020-01-01",
            "The first day is after the last day.",
        ),
        ("last_day=2020-02-31", "Write a date such as 2026-01-31."),
        ("closing_balance=some", "Write a balance such as 1,234.56."),
        ("currency=XXX", "Choose a currency from the list."),
        ("date_order=guess", "Choose the order of day and month."),
        (
            "source_sign=guess",
            "Choose how the file writes a purchase.",
        ),
        ("closing_balance=+", "because you changed nothing"),
        ("", "because you changed nothing"),
    ] {
        let page = waiting.refuse(&format!("revision=1&{form}")).await;
        assert!(page.has(reason), "{form}");
    }
}

#[tokio::test]
async fn both_printed_values_are_shown_and_the_right_one_can_be_confirmed() {
    let files = pair(&csv_of(0), &[STATEMENT, "New balance|$1,699.75"]);
    let mut waiting = Waiting::new(&files).await;
    let page = waiting.open().await;
    assert!(page.has("The PDF shows several closing balances."));
    assert!(page.has("699.75, on page 1") && page.has("1,699.75, on page 2"));
    assert!(page.has("80.00, on page 1"));
    assert!(!page.has("name=\"opening_balance\""));

    waiting.refuse("revision=1&closing_balance=1,699.75").await;
    let saved = waiting.save("revision=1&closing_balance=699.75").await;

    assert_eq!(saved.goes_to(), "/");
    assert!(waiting.is_recorded().await);
}

#[tokio::test]
async fn a_value_the_pdf_states_stays_when_the_owner_sends_another() {
    let files = pair(&csv_of(0), &[STATEMENT, "New balance|$1,699.75"]);
    let mut waiting = Waiting::new(&files).await;

    let form = "revision=1&closing_balance=1,699.75&opening_balance=1,080.00";
    let page = waiting.refuse(form).await;

    assert!(page.has("do not add up"));
}

#[tokio::test]
async fn a_transaction_that_differs_is_shown_without_a_way_to_approve_it() {
    let csv = csv_of(0).replace("SYNTHETIC CAFE,4.25", "SYNTHETIC CAFE,4.52");
    let kiosk = |day| format!("2020-01-{day},2020-01-{day},SYNTHETIC KIOSK,9.00,\n");
    let printed = "Jan 20|Jan 20|SYNTHETIC KIOSK|$9.00\nJan 21|Jan 21|SYNTHETIC KIOSK|$9.00";
    let files = pair(
        &format!("{csv}{}{}", kiosk(20), kiosk(21)),
        &[&format!("{STATEMENT}\n{printed}").replace("699.75", "717.75")],
    );
    let mut waiting = Waiting::new(&files).await;

    let page = waiting.open().await;

    assert!(page.has("CSV line 2") && page.has("SYNTHETIC CAFE") && page.has("-4.52"));
    assert!(page.has("PDF page 1") && page.has(">4.25<"));
    assert!(!page.has("Check and save"));
    let page = waiting.refuse(&format!("revision=1&{RIGHT_VALUES}")).await;
    assert!(page.has("The CSV has a transaction that the PDF does not show."));
    assert!(!waiting.is_recorded().await);
}

#[tokio::test]
async fn questions_about_a_csv_are_answered_one_by_one() {
    let month_first = "Date,Posting Date,Description,Amount\n\
        01/03/2020,01/04/2020,SYNTHETIC CAFE,-4.25\n\
        01/05/2020,01/06/2020,SYNTHETIC SHOP,-615.50\n";
    let day_first = "Date,Posting Date,Description,Amount\n\
        03/01/2020,04/01/2020,SYNTHETIC CAFE,4.25\n\
        05/01/2020,06/01/2020,SYNTHETIC SHOP,615.50\n";
    for (csv, date_order, source_sign) in [
        (month_first, "month_first", "purchases_negative"),
        (day_first, "day_first", "purchases_positive"),
    ] {
        let files = csv_alone(csv);
        let mut waiting = Waiting::new(&files).await;
        let page = waiting.open().await;
        for question in ["csv_currency", "date_order", "source_sign"] {
            assert!(page.has(&format!("name=\"{question}\"")), "{question}");
        }
        assert!(!page.has("name=\"columns\"") && !page.has("name=\"closing_balance\""));

        let first = format!("revision=1&csv_currency=CAD&source_sign={source_sign}");
        assert_eq!(waiting.save(&first).await.goes_to(), "/");
        let page = waiting.open().await;
        assert!(page.has("name=\"date_order\"") && !page.has("name=\"csv_currency\""));
        assert!(page.has("Check and save"));
        let second = format!("revision=2&date_order={date_order}");
        assert_eq!(waiting.save(&second).await.goes_to(), "/");
        assert!(waiting.open().await.has("name=\"closing_balance\""));
        let third = format!("revision=3&{RIGHT_VALUES}");
        assert_eq!(waiting.save(&third).await.goes_to(), "/");

        assert!(waiting.is_recorded().await, "{date_order}");
    }
}

#[tokio::test]
async fn a_row_that_an_answer_makes_unreadable_is_shown() {
    let csv = "Date,Posting Date,Description,Amount\n\
        01/03/2020,01/04/2020,SYNTHETIC CAFE,-4.25\n\
        01/05/2020,01/36/2020,SYNTHETIC SHOP,-615.50\n";
    let files = csv_alone(csv);
    let mut waiting = Waiting::new(&files).await;
    let first = "revision=1&csv_currency=CAD&source_sign=purchases_negative";
    assert_eq!(waiting.save(first).await.goes_to(), "/");

    let second = "revision=2&date_order=month_first";
    assert_eq!(waiting.save(second).await.goes_to(), "/");

    let page = waiting.refuse(&format!("revision=3&{RIGHT_VALUES}")).await;

    assert!(page.has("A row of the CSV cannot be read as a transaction."));
    assert!(page.has("CSV line 3") && page.has("This row cannot be read."));
}

#[tokio::test]
async fn equal_balances_ask_the_owner_to_confirm_the_direction() {
    let csv = "Date,Posting Date,Description,Amount\n\
        2020-01-03,2020-01-04,SYNTHETIC SHOP,4.25\n\
        2020-01-05,2020-01-06,SYNTHETIC PAYMENT,-4.25\n";
    let files = csv_alone(csv);
    let mut waiting = Waiting::new(&files).await;
    let sign = "revision=1&csv_currency=CAD&source_sign=purchases_positive";
    assert_eq!(waiting.save(sign).await.goes_to(), "/");
    let values = RIGHT_VALUES.replace("699.75", "80.00");

    let page = waiting.refuse(&format!("revision=2&{values}")).await;

    assert!(page.has("The amounts are the right way round"));
    assert!(page.has("How StatementProof reads the amounts"));
    let shop = "<td>SYNTHETIC SHOP</td><td>You owe more</td><td class=\"amount\">-4.25</td>";
    assert!(page.has(shop));
    assert!(page.has("name=\"confirm-direction\"") && !page.has("checked"));
    assert!(!waiting.is_recorded().await);

    let confirmed = format!("revision=2&{values}&confirm-direction=yes");
    assert_eq!(waiting.save(&confirmed).await.goes_to(), "/");
    assert!(waiting.is_recorded().await);
}

#[tokio::test]
async fn a_repeated_bank_id_and_a_wrong_account_need_the_word_of_the_owner() {
    let csv = "Transaction ID,Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)\n\
        7,2020-01-03,2020-01-04,SYNTHETIC CAFE,4.25,\n\
        7,2020-01-15,2020-01-16,SYNTHETIC SHOP,615.50,\n";
    let files = csv_alone(csv);
    let mut waiting = Waiting::new(&files).await;
    let mistyped = RIGHT_VALUES.replace("1234", "1243");
    let form = format!("revision=1&{mistyped}");
    let page = waiting.refuse(&form).await;
    assert!(page.has("The bank gave the same ID to different transactions."));
    assert!(page.has("Export this statement without the bank's IDs"));
    assert!(!page.has("confirm-direction"));
    let form = format!("{form}&confirm-no_bank_ids=yes");
    assert_eq!(waiting.save(&form).await.goes_to(), "/");
    assert!(waiting.browser.home_when_done().await.has("•••• 1243"));

    files.write("home", "alone.pdf", statement_pdf(&[STATEMENT]));
    waiting.browser.post("/workspaces/home/process", "").await;
    let home = waiting.browser.home_when_done().await;
    waiting.item = home.links_to("/workspaces/home/items/").remove(0);

    let page = waiting.open().await;
    assert!(page.has("recorded before under another account number"));
    assert!(page.has("I will not import the file with the other number"));
    assert!(page.has("Check and save"));
    let page = waiting
        .refuse("revision=1&confirm-another_account=yes")
        .await;
    assert!(page.has("name=\"confirm-another_account\" value=\"yes\" checked"));
    let both = "revision=1&confirm-another_account=yes&confirm-no_bank_ids=yes";
    assert_eq!(waiting.save(both).await.goes_to(), "/");
    assert!(waiting.is_recorded().await);
}

#[tokio::test]
async fn a_csv_without_column_names_gets_them_from_the_owner() {
    let rows = csv_of(0).split_once('\n').unwrap().1.to_owned();
    let files = csv_alone(&rows);
    let mut waiting = Waiting::new(&files).await;
    assert!(waiting.open().await.has("name=\"columns\""));

    let names = "Transaction+Date,Posting+Date,Description,Debit+(CAD),Credit+(CAD)";
    let saved = waiting.save(&format!("revision=1&columns={names}")).await;

    assert_eq!(saved.goes_to(), "/");
    assert!(
        waiting
            .open()
            .await
            .has("There is no PDF to check this CSV.")
    );
}

#[tokio::test]
async fn a_pdf_without_a_csv_asks_the_owner_nothing() {
    let files = BankFiles::new(&["home"]);
    files.write("home", "alone.pdf", pdf_of(0));
    let mut waiting = Waiting::new(&files).await;

    let page = waiting.open().await;

    assert!(page.has("only AI can read the transactions of a PDF."));
    assert!(!page.has("Check and save"));
    let page = waiting.refuse(&format!("revision=1&{RIGHT_VALUES}")).await;
    assert!(page.has("only AI can read the transactions of a PDF."));
}
