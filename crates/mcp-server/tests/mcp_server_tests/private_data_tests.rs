use serde_json::{Value, json};
use statementproof_pdf_drawing::draw_pages;

use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use crate::mood::Mood;
use crate::shown_forms::without_facts;
use crate::synthetic_statement::text_of;
use crate::written_reading::written_reading;

const MOST_ANSWERS: usize = 100;
const PRINTED: [&str; 17] = [
    "1234",
    "4.25",
    "4.26",
    "425",
    "615",
    "699",
    "80.00",
    "80,00",
    "1,939",
    "2,559",
    "9,999",
    "SYNTHETIC",
    "CAFE",
    "SHOP",
    "EXTRA",
    "NOTES",
    "$",
];
const NAMES_OF_FILES: [&str; 12] = [
    "notes-",
    "synthetic",
    "differs-",
    "alone-",
    ".csv",
    ".pdf",
    ".ofx",
    ".xlsx",
    "statements/",
    "outbox/",
    "/state",
    "CAD",
];

fn with_every_kind_of_statement() -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files.add_month("home", 3);
    let differs = text_of(1) + "\nFeb 20|Feb 21|SYNTHETIC EXTRA|$4.26";
    files.write("home", "differs-1234.pdf", draw_pages(&[differs]));
    files.write("home", "alone-1234.pdf", draw_pages(&[without_facts(2)]));
    files.write("home", "notes-1234.csv", "SYNTHETIC NOTES");
    files
}

fn shown(answer: &Value) -> String {
    let structured = &answer["structuredContent"];
    let mut shown = format!("{structured} {}", answer["content"]);
    if let Some(random) = structured["pages"][0]["page"].as_str() {
        shown = shown.replace(random, "random");
    }
    shown
}

fn assert_hides(answer: &Value, private: &[&str]) {
    let shown = shown(answer);
    for private in private {
        assert!(!shown.contains(private), "{private} in {shown}");
    }
}

#[tokio::test]
async fn no_page_shows_a_merchant_an_account_number_or_an_amount() {
    let files = with_every_kind_of_statement();
    let assistant = Assistant::connect(&files.settings("home", "")).await;
    let mut answer = assistant.call("read_pages", json!({})).await;
    let mut wrong_answers = 0;

    while answer["structuredContent"]["pages"] != json!([]) {
        assert_hides(&answer, &PRINTED);
        let pages = &answer["structuredContent"]["pages"];
        let mood = if wrong_answers < 2 {
            Mood::Invents
        } else {
            Mood::LeavesOneOut
        };
        wrong_answers += 1;
        assert!(wrong_answers < MOST_ANSWERS);
        let reading = written_reading(pages, |lines| mood.read(lines));
        answer = assistant.call("read_pages", reading).await;
    }

    assert!(wrong_answers > 3);
    assert_hides(&answer, &PRINTED);
}

#[tokio::test]
async fn no_other_answer_contains_statement_data_file_names_or_folders() {
    let files = with_every_kind_of_statement();
    let assistant = Assistant::connect(&files.settings("home", "")).await;
    let unread = assistant.call("export_statements", json!({})).await;
    assistant.read_pages(Mood::Careful).await;

    let mut answers = vec![unread];
    for (tool, arguments) in [
        ("list_statements", json!({})),
        ("export_statements", json!({})),
        ("export_statements", json!({"scope": "everything"})),
        ("export_statements", json!({"formats": ["csv", "xlsx"]})),
        ("list_statements", json!({})),
        ("read_pages", json!({})),
        ("export_statements", json!({"workspace": "4.25"})),
    ] {
        answers.push(assistant.call(tool, arguments).await);
    }

    let exported = &answers[2]["structuredContent"];
    assert_eq!(exported["waiting"].as_array().unwrap().len(), 2);
    let listed = answers[5]["structuredContent"].to_string();
    assert!(listed.contains("statement_missing"));
    for answer in answers {
        assert_hides(&answer, &PRINTED);
        assert_hides(&answer, &NAMES_OF_FILES);
    }
}
