use rmcp::model::ElicitResult;
use serde_json::{Value, json};

use crate::assistant::{Assistant, Owner, accept, decline, ways_to_ask};
use crate::scanned_files::ScannedFiles;
use crate::shown_forms::{exported, message, names, ofx_in, with};
use crate::synthetic_statement::text_of;

const EVERY_FACT: [&str; 6] = [
    "account",
    "first_day",
    "last_day",
    "opening_balance",
    "closing_balance",
    "balance_date",
];

fn suggested(form: &Value) -> Value {
    let questions = form["requestedSchema"]["properties"].as_object().unwrap();
    let suggested = questions
        .iter()
        .filter(|(_, question)| !question["default"].is_null())
        .map(|(name, question)| (name.clone(), question["default"].clone()));
    Value::Object(suggested.collect())
}

async fn export(
    scanned: &ScannedFiles,
    answer: impl Fn(usize, &Value) -> ElicitResult + Send + Sync + 'static,
) -> (Value, Vec<Value>) {
    let [way, _] = ways_to_ask();
    let owner = Owner::answering(answer);
    let assistant = Assistant::connect_for(owner, &scanned.settings(""), way).await;
    let result = assistant.export(json!({})).await;
    (result, assistant.forms())
}

#[tokio::test]
async fn a_scan_is_exported_after_the_owner_compared_and_corrected_it() {
    let misread = text_of(0).replace("1234", "1284");
    let scanned = ScannedFiles::recognized_as(&misread);

    let (result, forms) = export(&scanned, |_, form| {
        let paper = json!({ "account": "1234", "confirm_scan": true });
        accept(with(&suggested(form), paper))
    })
    .await;

    assert_eq!(forms.len(), 1);
    let form = &forms[0];
    assert_eq!(names(form)[..6], EVERY_FACT);
    assert_eq!(names(form)[6..], ["confirm_scan", "read_again"]);
    assert_eq!(suggested(form)["account"], "1284");
    assert_eq!(suggested(form)["closing_balance"], "699.75");
    assert!(
        message(form).ends_with(
            "Transactions on the scan. A purchase is negative:\n\
            - 2020-01-04, -4.25, \"SYNTHETIC CAFE\"\n\
            - 2020-01-16, -615.50, \"SYNTHETIC SHOP\""
        ),
        "{}",
        message(form)
    );
    assert_eq!(result["exports"], exported(2));
    assert!(ofx_in(&scanned.files).contains("1234</ACCTID>"));
}

#[tokio::test]
async fn a_scan_that_nobody_compared_is_never_exported() {
    let scanned = ScannedFiles::recognized_as(&text_of(0));

    let (result, forms) = export(&scanned, |shown, form| {
        if shown == 0 {
            accept(suggested(form))
        } else {
            decline()
        }
    })
    .await;

    assert_eq!(forms.len(), 2);
    assert_eq!(
        result["waiting"][0]["causes"],
        json!(["scan_not_confirmed"])
    );
    assert_eq!(result["exports"], json!([]));
}

#[tokio::test]
async fn a_scan_that_does_not_add_up_says_what_helps() {
    let misread = text_of(0).replace("$615.50", "$815.50");
    let scanned = ScannedFiles::recognized_as(&misread);

    let (result, forms) = export(&scanned, |_, _| decline()).await;

    assert!(message(&forms[0]).contains("scan the paper again with 400 dpi"));
    assert_eq!(names(&forms[0])[..6], EVERY_FACT);
    assert_eq!(forms[0]["requestedSchema"].get("required"), None);
    assert_eq!(result["exports"], json!([]));
}

#[tokio::test]
async fn a_scan_is_never_compared_in_the_conversation() {
    let scanned = ScannedFiles::recognized_as(&text_of(0));
    let in_words = scanned.settings("[assistant]\nmay_pass_answers = true");
    let assistant = Assistant::connect(&in_words).await;

    let result = assistant.export(json!({})).await;

    assert_eq!(result["waiting"][0]["question"], "not_possible");
    assert_eq!(result.get("questions"), None);
    let seen = result.to_string();
    for printed in ["1234", "699", "615", "SYNTHETIC"] {
        assert!(!seen.contains(printed), "{seen}");
    }
}

#[tokio::test]
async fn a_scan_without_tesseract_names_the_command_that_installs_it() {
    let scanned = ScannedFiles::recognized_as(&text_of(0));
    std::fs::remove_file(&scanned.tesseract).unwrap();

    let (result, forms) = export(&scanned, |_, _| accept(json!({}))).await;

    assert!(message(&forms[0]).contains("\"brew install tesseract\""));
    assert_eq!(names(&forms[0]), [""; 0]);
    assert_eq!(
        result["waiting"][0]["causes"],
        json!(["scan_needs_tesseract"])
    );
}

#[tokio::test]
async fn a_value_the_scan_does_not_show_has_to_be_answered() {
    let without_it = text_of(0).replace("|$699.75|", "||");
    let scanned = ScannedFiles::recognized_as(&without_it);

    let (_, forms) = export(&scanned, |_, _| decline()).await;

    let required = &forms[0]["requestedSchema"]["required"];
    assert_eq!(*required, json!(["closing_balance"]));
}
