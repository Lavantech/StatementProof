use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use statementproof_made_up_statements::draw_pages;

use crate::assistant::{Assistant, Owner, accept, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::mood::Mood;
use crate::shown_forms::{without_facts, without_outbox};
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
    let files = BankFiles::new();
    files.add_month(0);
    files.add_month(3);
    let differs = text_of(1) + "\nFeb 20|Feb 21|SYNTHETIC EXTRA|$4.26";
    files.write("differs-1234.pdf", draw_pages(&[differs]));
    files.write("alone-1234.pdf", draw_pages(&[without_facts(2)]));
    files.write("notes-1234.csv", "SYNTHETIC NOTES");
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

fn without(answer: &Value, folder: &Path) -> Value {
    let shown = answer.to_string().replace(folder.to_str().unwrap(), "");
    serde_json::from_str(&shown).unwrap()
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
    let assistant = Assistant::connect(&files.settings("")).await;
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
async fn no_other_answer_contains_statement_data_or_file_names() {
    let files = with_every_kind_of_statement();
    let outbox = fs::canonicalize(files.folder("outbox")).unwrap();
    let assistant = Assistant::connect(&files.settings("")).await;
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
        ("export_statements", json!({"folder": "/4.25"})),
    ] {
        answers.push(assistant.call(tool, arguments).await);
    }

    let exported = &answers[2]["structuredContent"];
    assert_eq!(exported["waiting"].as_array().unwrap().len(), 2);
    let listed = answers[5]["structuredContent"].to_string();
    assert!(listed.contains("statement_missing"));
    for answer in answers {
        let answer = without(&answer, &outbox);
        assert_hides(&answer, &PRINTED);
        assert_hides(&answer, &NAMES_OF_FILES);
    }
}

#[tokio::test]
async fn only_an_export_names_the_folder_that_the_user_typed() {
    let files = with_every_kind_of_statement();
    let folder = files.folder("budget");
    let owner = Owner::answering(move |shown, _| match shown {
        0 => accept(json!({ "folder": folder })),
        _ => accept(json!({ "folder": "budget" })),
    });
    let [way, _] = ways_to_ask();
    let assistant = Assistant::connect_for(owner, &without_outbox(&files, ""), way).await;
    assistant.read_pages(Mood::Careful).await;

    for (tool, error) in [
        ("export_statements", json!("export_folder_required")),
        ("ask_where_to_save", Value::Null),
        ("export_statements", Value::Null),
        ("ask_where_to_save", json!("full_path_required")),
        ("list_statements", Value::Null),
    ] {
        let answer = assistant.call(tool, json!({})).await;
        assert_eq!(answer["structuredContent"]["error"], error);
        let exports = &answer["structuredContent"]["exports"];
        if exports.is_null() {
            assert_hides(&answer, &["budget"]);
        } else {
            let saved_in = answer["structuredContent"]["saved_in"].as_str().unwrap();
            assert!(saved_in.ends_with("/budget"), "{answer}");
        }
    }
}
