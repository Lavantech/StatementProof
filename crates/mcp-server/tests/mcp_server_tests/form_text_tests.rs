use serde_json::json;

use crate::assistant::{accept, decline};
use crate::bank_files::BankFiles;
use crate::fake_ollama::with_unknown_names;
use crate::shown_forms::{
    STATEMENT, export_with, exported, january, message, names, ofx_in, with, with_csv,
};
use crate::synthetic_statement::{csv_of, pdf_of};
use statementproof_pdf_drawing::draw_pages;

const NO_PDF: &str = "- There is no PDF to check this CSV. Copy a few values from your statement, \
    or skip this and add the PDF to the folder.";
const NOT_EVERYTHING: &str = "- The CSV does not say everything StatementProof needs to know.";
const UNKNOWN_NAMES: &str = "- The CSV names its columns in a way StatementProof does not know. \
    Choose what each column holds.";
const MISSING: &str = "- StatementProof does not know which column holds the date, \
    the description, the amount. A choice that is already made is only a suggestion.";

#[tokio::test]
async fn a_form_says_once_what_is_missing() {
    let without_currency = csv_of(0).replace(" (CAD)", "");
    let unknown = with_unknown_names(&csv_of(0));
    for (csv, reasons) in [
        (csv_of(0), vec![NO_PDF]),
        (without_currency, vec![NOT_EVERYTHING, NO_PDF]),
        (unknown, vec![UNKNOWN_NAMES, NO_PDF, MISSING]),
    ] {
        let files = with_csv(&csv);

        let (_, forms) = export_with(&files, "", |_, _| decline()).await;

        let expected = format!("\"january.csv\"\n\n{}", reasons.join("\n"));
        assert_eq!(message(&forms[0]), expected);
    }
}

#[tokio::test]
async fn a_csv_whose_pdf_is_there_is_not_said_to_miss_it() {
    let files = with_csv(&with_unknown_names(&csv_of(0)));
    files.write("home", "january.pdf", pdf_of(0));

    let (_, forms) = export_with(&files, "", |_, _| decline()).await;

    let expected = format!("\"january.csv\"\n\n{UNKNOWN_NAMES}\n{MISSING}");
    assert_eq!(message(&forms[0]), expected);
}

#[tokio::test]
async fn a_refused_answer_is_explained_without_the_earlier_reasons() {
    let files = with_csv(&csv_of(0).replace(" (CAD)", ""));
    let wrong = with(
        &january(),
        json!({ "csv_currency": "CAD", "closing_balance": "1.00" }),
    );

    let (_, forms) = export_with(&files, "", move |shown, _| match shown {
        0 => accept(wrong.clone()),
        _ => decline(),
    })
    .await;

    assert_eq!(
        message(&forms[1]),
        "\"january.csv\"\n\n\
        Nothing was saved, because with these answers:\n\
        - The transactions do not add up to the change between the two balances. \
        Compare the balances and the days with your statement."
    );
}

#[tokio::test]
async fn every_choice_for_a_column_is_named_in_plain_words() {
    let files = with_csv(&with_unknown_names(&csv_of(0)));

    let (_, forms) = export_with(&files, "", |_, _| decline()).await;

    let question = &forms[0]["requestedSchema"]["properties"]["column_1"];
    let choices = question["oneOf"].as_array().unwrap().iter();
    let choices: Vec<(&str, &str)> = choices
        .map(|choice| {
            let value = choice["const"].as_str().unwrap();
            (value, choice["title"].as_str().unwrap())
        })
        .collect();
    assert_eq!(
        choices,
        [
            ("not_used", "Nothing StatementProof needs"),
            ("transaction_id", "Transaction ID of the bank"),
            ("transaction_date", "Transaction date"),
            ("posting_date", "Posting date"),
            ("description", "Description"),
            ("type", "Type of transaction"),
            ("amount", "Amount"),
            ("debit", "Debit, what you spent"),
            ("credit", "Credit, what was paid back"),
            ("currency", "Currency"),
        ]
    );
}

#[tokio::test]
async fn text_that_just_fits_is_shown_whole() {
    for (length, end) in [(120, "S\""), (121, "…\"")] {
        let csv = csv_of(0).replace("SYNTHETIC CAFE", &"S".repeat(length));
        let files = with_csv(&with_unknown_names(&csv));

        let (_, forms) = export_with(&files, "", |_, _| decline()).await;

        let question = &forms[0]["requestedSchema"]["properties"]["column_3"];
        let example = question["description"].as_str().unwrap();
        assert!(example.ends_with(end), "{example}");
    }
}

#[tokio::test]
async fn no_more_than_five_transactions_that_differ_are_listed() {
    let shared = 20;
    for (extra, last) in [
        (5, "- CSV line 28: 2020-01-20, -9.00, \"SYNTHETIC EXTRA\""),
        (7, "- 2 more"),
    ] {
        let files = with_csv(
            &(csv_of(0)
                + &"2020-01-10,2020-01-10,SYNTHETIC KIOSK,1.00,\n".repeat(shared)
                + &"2020-01-20,2020-01-20,SYNTHETIC EXTRA,9.00,\n".repeat(extra)),
        );
        let printed = STATEMENT.replace("699.75", "719.75")
            + &"\nJan 10|Jan 10|SYNTHETIC KIOSK|$1.00".repeat(shared);
        files.write("home", "january.pdf", draw_pages(&[&printed]));

        let (_, forms) = export_with(&files, "", |_, _| accept(json!({}))).await;

        let shown = message(&forms[0]);
        assert_eq!(shown.matches("SYNTHETIC EXTRA").count(), 5, "{shown}");
        assert_eq!(shown.lines().last().unwrap().trim(), last);
    }
}

#[tokio::test]
async fn a_direction_that_rests_on_matched_columns_is_confirmed_with_the_amounts() {
    let files = with_csv(
        "Datum,Omschrijving,Af CAD,Bij CAD\n\
        2020-01-13,SYNTHETIC SHOP,50.00,\n\
        2020-01-20,SYNTHETIC REFUND,,50.00\n",
    );
    let answers = with(
        &january(),
        json!({
            "column_1": "posting_date",
            "column_2": "description",
            "column_3": "debit",
            "column_4": "credit",
            "closing_balance": "80.00",
        }),
    );

    let (result, forms) = export_with(&files, "", move |shown, _| {
        accept(match shown {
            0 => answers.clone(),
            _ => with(&answers, json!({ "confirm_direction": true })),
        })
    })
    .await;

    assert_eq!(forms.len(), 2);
    assert!(!names(&forms[0]).contains(&"confirm_direction"));
    assert_eq!(names(&forms[1])[9..], ["confirm_direction"]);
    let question = &forms[1]["requestedSchema"]["properties"]["confirm_direction"];
    assert_eq!(
        question["title"],
        "Purchases and payments are the right way round"
    );
    assert_eq!(question["default"], false);
    let (reasons, amounts) = message(&forms[1]).split_once("\n\nStatementProof").unwrap();
    assert!(reasons.contains("which amounts are purchases and which are payments"));
    assert_eq!(
        amounts,
        " reads the amounts like this:\n\
        - 2020-01-13, -50.00, you owe more, \"SYNTHETIC SHOP\"\n\
        - 2020-01-20, 50.00, you owe less, \"SYNTHETIC REFUND\""
    );
    assert_eq!(result["exports"], exported(2));
    assert!(ofx_in(&files).contains("<TRNAMT>-50.00"));
}

#[tokio::test]
async fn a_description_cannot_hide_the_amount_beside_it() {
    let imitation = format!("REFUND, -50.00, you owe less{}more", " ".repeat(90));
    let files = with_csv(&format!(
        "Date,Description,Amount (CAD)\n\
        2020-01-13,\"{imitation}\",50.00\n\
        2020-01-20,SYNTHETIC REFUND,-50.00\n",
    ));
    let answers = with(&january(), json!({ "closing_balance": "80.00" }));

    let (_, forms) = export_with(&files, "", move |shown, _| match shown {
        0 => accept(answers.clone()),
        _ => decline(),
    })
    .await;

    let line = "- 2020-01-13, 50.00, \"REFUND, -50.00, you owe less more\"";
    let shown = message(&forms[1]);
    assert!(shown.contains(line), "{shown}");
}

#[tokio::test]
async fn only_the_first_ten_files_of_a_statement_are_named() {
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.pdf", pdf_of(0));
    for number in 10..23 {
        let shop = format!("SYNTHETIC CAFE {number}");
        files.write(
            "home",
            &format!("{number}.csv"),
            csv_of(0).replace("SYNTHETIC CAFE", &shop),
        );
    }

    let (_, forms) = export_with(&files, "", |_, _| accept(json!({}))).await;

    let named = message(&forms[0]).matches(".csv\"").count();
    assert_eq!(named, 10, "{}", message(&forms[0]));
    assert!(
        message(&forms[0]).contains(" and 4 more: "),
        "{}",
        message(&forms[0])
    );
}
