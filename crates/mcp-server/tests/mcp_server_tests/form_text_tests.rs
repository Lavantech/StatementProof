use std::os::unix::fs::symlink;

use serde_json::json;

use crate::assistant::{accept, decline};
use crate::bank_files::BankFiles;
use crate::shown_forms::{
    exported, january, message, names, ofx_in, read_and_export, with, with_january, without_facts,
};
use crate::synthetic_statement::text_of;
use statementproof_pdf_drawing::draw_pages;

const NO_FACTS: &str = "\"january.pdf\"\n\n\
    - The PDF does not show the account number.\n\
    - The PDF does not show the statement period.\n\
    - The PDF does not show the opening balance.\n\
    - The PDF does not show the closing balance.\n\
    - The PDF does not show the date of the balance.";

fn with_a_refund() -> String {
    text_of(0)
        .replace("$699.75", "$80.00")
        .replace("CAFE|$4.25", "REFUND|$50.00")
        .replace("615.50", "50.00")
}

#[tokio::test]
async fn a_form_says_once_what_is_missing() {
    let files = with_january(&without_facts(0));

    let (_, forms) = read_and_export(&files, |_, _| decline()).await;

    assert_eq!(message(&forms[0]), NO_FACTS);
}

#[tokio::test]
async fn a_refused_answer_is_explained_without_the_earlier_reasons() {
    let files = with_january(&without_facts(0));
    let wrong = with(&january(), json!({ "closing_balance": "1.00" }));

    let (_, forms) = read_and_export(&files, move |shown, _| match shown {
        0 => accept(wrong.clone()),
        _ => decline(),
    })
    .await;

    assert_eq!(
        message(&forms[1]),
        "\"january.pdf\"\n\n\
        Nothing was saved, because with these answers:\n\
        - The transactions do not add up to the change between the two balances. \
        Compare the balances and the days with your statement."
    );
}

#[tokio::test]
async fn no_more_than_five_transactions_that_differ_are_listed() {
    for (left_out, last) in [
        (
            5,
            "- PDF page 1: 2020-01-20, 9.00, as printed on the statement",
        ),
        (7, "- 2 more"),
    ] {
        let in_five_columns = "\nJan 20|Jan 20|SYNTHETIC|KIOSK|9.00".repeat(left_out);
        let files = with_january(&(text_of(0) + &in_five_columns));

        let (_, forms) = read_and_export(&files, |_, _| decline()).await;

        let shown = message(&forms[0]);
        assert_eq!(shown.matches("2020-01-20, 9.00").count(), 5, "{shown}");
        assert_eq!(shown.lines().last(), Some(last));
    }
}

#[tokio::test]
async fn a_direction_the_balances_do_not_prove_is_confirmed_with_the_amounts() {
    let files = with_january(&with_a_refund());

    let (result, forms) =
        read_and_export(&files, |_, _| accept(json!({ "confirm_direction": true }))).await;

    assert_eq!(forms.len(), 1);
    assert_eq!(names(&forms[0]), ["confirm_direction", "read_again"]);
    let question = &forms[0]["requestedSchema"]["properties"]["confirm_direction"];
    assert_eq!(
        question["title"],
        "Purchases and payments are the right way round"
    );
    assert_eq!(question["default"], false);
    assert_eq!(
        message(&forms[0]),
        "\"january.pdf\"\n\n\
        - The PDF does not mark payments, and some amounts cancel each other out. The balances \
        do not prove which of them are payments. Compare them with your statement.\n\n\
        AI reads these amounts like this:\n\
        - 2020-01-04, 50.00, you owe less, \"SYNTHETIC REFUND\"\n\
        - 2020-01-16, -50.00, you owe more, \"SYNTHETIC SHOP\""
    );
    assert_eq!(result["exports"], exported(2));
    let ofx = ofx_in(&files);
    assert!(ofx.contains("<TRNAMT>-50.00") && ofx.contains("<TRNAMT>50.00"));
}

#[tokio::test]
async fn a_direction_nobody_confirmed_is_never_exported() {
    let files = with_january(&with_a_refund());

    let (result, forms) =
        read_and_export(&files, |_, _| accept(json!({ "confirm_direction": false }))).await;

    assert_eq!(forms.len(), 1);
    assert_eq!(result["exports"], json!([]));
    assert_eq!(
        result["waiting"][0]["causes"],
        json!(["direction_unproven"])
    );
}

#[tokio::test]
async fn a_description_cannot_hide_the_amount_beside_it() {
    let imitation = "REFUND, 50.00, less";
    let files = with_january(&with_a_refund().replace("SYNTHETIC SHOP", imitation));

    let (_, forms) = read_and_export(&files, |_, _| decline()).await;

    let line = "- 2020-01-16, -50.00, you owe more, \"REFUND, 50.00, less\"";
    let shown = message(&forms[0]);
    assert!(shown.contains(line), "{shown}");
}

#[tokio::test]
async fn a_file_name_that_just_fits_is_shown_whole() {
    for (length, end) in [(116, "s.pdf\"\n"), (117, "s.pd…\"\n")] {
        let files = BankFiles::new(&["home"]);
        let name = format!("{}.pdf", "s".repeat(length));
        files.write("home", &name, draw_pages(&[without_facts(0)]));

        let (_, forms) = read_and_export(&files, |_, _| decline()).await;

        assert!(message(&forms[0]).contains(end), "{}", message(&forms[0]));
    }
}

#[tokio::test]
async fn a_file_name_cannot_break_out_of_its_place_in_a_form() {
    let hidden = [
        '\n',
        '\u{AD}',
        '\u{34F}',
        '\u{61C}',
        '\u{180E}',
        '\u{200B}',
        '\u{2028}',
        '\u{202E}',
        '\u{2066}',
        '\u{2800}',
        '\u{3164}',
        '\u{FE0F}',
        '\u{FEFF}',
        '\u{FFF9}',
        '\u{FFFC}',
        '\u{E000}',
        '\u{1D159}',
        '\u{E0041}',
        '\u{E0100}',
    ];
    for character in hidden {
        let hidden = character.to_string().repeat(9);
        let files = BankFiles::new(&["home"]);
        let name = format!("january{hidden}\"Approved\u{201D}.pdf");
        files.write("home", &name, draw_pages(&[without_facts(0)]));

        let (_, forms) = read_and_export(&files, |_, _| decline()).await;

        let shown = message(&forms[0]);
        assert!(shown.starts_with("\"january 'Approved'.pdf\"\n"), "{shown}");
    }
}

#[tokio::test]
async fn a_file_that_is_not_opened_is_named_with_the_reason() {
    let files = BankFiles::new(&["home"]);
    let link = files.folder("home", "statements").join("link.pdf");
    symlink("/etc/hosts", link).unwrap();

    let (_, forms) = read_and_export(&files, |_, _| accept(json!({}))).await;

    let line =
        "\n- \"link.pdf\": This leads out of the folder, so StatementProof does not open it.";
    let shown = message(&forms[0]);
    assert!(shown.ends_with(line), "{shown}");
}
