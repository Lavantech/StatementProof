use rmcp::model::ElicitResult;
use serde_json::{Value, json};

use crate::assistant::{Assistant, Owner, accept, decline, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood, with_unknown_names};
use crate::shown_forms::{
    STATEMENT, export, export_with, exported, january, message, names, ofx_in, suggested, with,
    with_csv,
};
use crate::synthetic_statement::{csv_of, pdf_of};
use statementproof_pdf_drawing::draw_pages;

const RIGHT: [&str; 5] = [
    "transaction_date",
    "posting_date",
    "description",
    "debit",
    "credit",
];
const NOTHING: [&str; 5] = ["not_used"; 5];

fn columns(fields: &[&str]) -> Value {
    let names = (1..).map(|position| format!("column_{position}"));
    let fields = fields.iter().map(|field| json!(field));
    Value::Object(names.zip(fields).collect())
}

fn unknown_csv_with_its_pdf() -> BankFiles {
    let files = with_csv(&with_unknown_names(&csv_of(0)));
    files.write("home", "january.pdf", pdf_of(0));
    files
}

fn one_after_another(answers: Vec<Value>) -> impl Fn(usize, &Value) -> ElicitResult {
    move |shown, _| answers.get(shown).cloned().map_or_else(decline, accept)
}

#[tokio::test]
async fn a_match_the_ai_proposed_is_only_used_after_the_user_confirms_it() {
    let files = unknown_csv_with_its_pdf();
    let ollama = FakeOllama::start(Mood::Right);

    let (ignored, forms) = export_with(&files, &ollama.settings(), |_, _| decline()).await;
    let answer = one_after_another(vec![columns(&RIGHT)]);
    let (result, _) = export_with(&files, &ollama.settings(), answer).await;

    assert_eq!(suggested(&forms[0]), RIGHT);
    assert!(message(&forms[0]).contains("is only a suggestion"));
    assert_eq!(ignored["exports"], json!([]));
    assert_eq!(result["exports"], exported(2));
}

#[tokio::test]
async fn columns_the_ai_could_not_match_are_left_to_the_user() {
    let mut partial = RIGHT;
    partial[2] = "not_used";
    for (mood, expected) in [
        (Mood::LeavesOneOut, partial),
        (Mood::Invents, NOTHING),
        (Mood::Busy, NOTHING),
    ] {
        let files = unknown_csv_with_its_pdf();
        let ollama = FakeOllama::start(mood);
        let answers = vec![columns(&partial), columns(&RIGHT)];

        let (result, forms) =
            export_with(&files, &ollama.settings(), one_after_another(answers)).await;

        assert_eq!(suggested(&forms[0]), expected);
        assert!(message(&forms[1]).contains("Nothing was saved"));
        assert_eq!(suggested(&forms[1]), partial);
        assert_eq!(result["exports"], exported(2));
    }
}

#[tokio::test]
async fn a_wrong_match_is_blocked_and_can_be_taken_back() {
    let files = unknown_csv_with_its_pdf();
    let unreadable = [RIGHT[2], RIGHT[1], RIGHT[0], RIGHT[3], RIGHT[4]];
    let reversed = [RIGHT[0], RIGHT[1], RIGHT[2], RIGHT[4], RIGHT[3]];
    let answers = vec![
        columns(&unreadable),
        columns(&reversed),
        json!({ "answer_again": true }),
        columns(&RIGHT),
    ];

    let (result, forms) = export_with(&files, "", one_after_another(answers)).await;

    assert!(message(&forms[1]).contains("A row of the CSV cannot be read as a transaction."));
    assert_eq!(suggested(&forms[1]), unreadable);
    assert_eq!(names(&forms[2]), ["answer_again"]);
    assert_eq!(suggested(&forms[3]), NOTHING);
    assert_eq!(result["exports"], exported(2));
}

#[tokio::test]
async fn the_next_file_with_the_same_names_suggests_the_confirmed_match() {
    let files = unknown_csv_with_its_pdf();
    let answer = one_after_another(vec![columns(&RIGHT)]);
    export_with(&files, "", answer).await;
    files.write("home", "february.csv", with_unknown_names(&csv_of(1)));
    files.write("home", "february.pdf", pdf_of(1));

    let answer = one_after_another(vec![columns(&RIGHT)]);
    let (result, forms) = export_with(&files, "", answer).await;

    assert_eq!(forms.len(), 1);
    assert_eq!(suggested(&forms[0]), RIGHT);
    assert_eq!(result["exports"][0]["first_day"], "2020-02-01");
}

#[tokio::test]
async fn a_choice_that_is_not_on_the_list_is_refused() {
    let files = unknown_csv_with_its_pdf();
    let mut invented = RIGHT;
    invented[1] = "balance";
    let mut repeated = RIGHT;
    repeated[1] = "description";
    let answers = vec![
        columns(&RIGHT[..4]),
        columns(&invented),
        columns(&repeated),
        columns(&NOTHING),
    ];

    let (result, forms) = export_with(&files, "", one_after_another(answers)).await;

    let reasons = [
        "Choose what each column holds.",
        "Choose what each column holds.",
        "Two columns cannot hold the same",
        "Nothing was saved, because with these answers:",
    ];
    assert_eq!(forms.len(), 5);
    for (form, reason) in forms[1..].iter().zip(reasons) {
        assert!(message(form).contains(reason), "{}", message(form));
    }
    assert_eq!(result["exports"], json!([]));
}

#[tokio::test]
async fn an_order_of_day_and_month_that_no_date_proves_is_asked() {
    let month_first = "Date,Posting Date,Description,Amount (CAD)\n\
        01/03/2020,01/04/2020,SYNTHETIC CAFE,-4.25\n\
        01/05/2020,01/06/2020,SYNTHETIC SHOP,-615.50\n";
    let day_first = "Date,Posting Date,Description,Amount (CAD)\n\
        03/01/2020,04/01/2020,SYNTHETIC CAFE,4.25\n\
        05/01/2020,06/01/2020,SYNTHETIC SHOP,615.50\n";
    for (csv, order) in [(month_first, "month_first"), (day_first, "day_first")] {
        let files = with_csv(csv);
        let answer = with(&january(), json!({ "date_order": order }));

        let (result, forms) = export_with(&files, "", one_after_another(vec![answer])).await;

        assert_eq!(names(&forms[0])[0], "date_order");
        assert_eq!(result["exports"], exported(2));
        assert!(ofx_in(&files).contains("<DTPOSTED>20200106"));
    }
}

#[tokio::test]
async fn a_row_that_an_answer_makes_unreadable_is_shown() {
    let files = with_csv(
        "Date,Posting Date,Description,Amount (CAD)\n\
        01/03/2020,01/04/2020,SYNTHETIC CAFE,-4.25\n\
        01/05/2020,01/36/2020,SYNTHETIC SHOP,-615.50\n",
    );
    let answer = with(&january(), json!({ "date_order": "month_first" }));

    let (result, forms) = export_with(&files, "", one_after_another(vec![answer])).await;

    assert_eq!(forms.len(), 2);
    assert!(message(&forms[1]).contains("- CSV line 3: this row cannot be read"));
    assert_eq!(result["exports"], json!([]));
}

#[tokio::test]
async fn a_csv_without_column_names_gets_them_from_the_user() {
    let rows = csv_of(0).split_once('\n').unwrap().1.to_owned();
    let files = with_csv(&rows);
    let columns = "Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)";
    let answer = with(&january(), json!({ "column_names": columns }));

    let (result, forms) = export_with(&files, "", one_after_another(vec![answer])).await;

    assert_eq!(names(&forms[0])[..2], ["column_names", "account"]);
    assert_eq!(result["exports"], exported(2));
}

#[tokio::test]
async fn a_repeated_bank_id_and_a_wrong_account_need_the_word_of_the_user() {
    let files = with_csv(
        "Transaction ID,Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)\n\
        7,2020-01-03,2020-01-04,SYNTHETIC CAFE,4.25,\n\
        7,2020-01-15,2020-01-16,SYNTHETIC SHOP,615.50,\n",
    );
    let configuration = files.settings("home", "");
    let [way, _] = ways_to_ask();
    let mistyped = with(&january(), json!({ "account": "1243" }));
    let owner = Owner::answering(one_after_another(vec![
        mistyped.clone(),
        with(&mistyped, json!({ "confirm_no_bank_ids": true })),
        json!({ "confirm_another_account": true }),
        json!({ "confirm_another_account": true, "confirm_no_bank_ids": true }),
    ]));
    let assistant = Assistant::connect_for(owner, &configuration, way).await;

    let first = assistant.ask("export_statements", json!({})).await;
    files.write("home", "january.pdf", draw_pages(&[STATEMENT]));
    let second = assistant.ask("export_statements", json!({})).await;

    let forms = assistant.forms();
    assert_eq!(forms.len(), 4);
    let asked = message(&forms[1]);
    assert!(asked.contains("The bank gave the same ID to different transactions."));
    assert!(names(&forms[1]).contains(&"confirm_no_bank_ids"));
    let other = message(&forms[2]);
    assert!(other.contains("recorded before under another account number"));
    let questions = &forms[3]["requestedSchema"]["properties"];
    assert_eq!(questions["confirm_another_account"]["default"], true);
    assert_eq!(questions["confirm_no_bank_ids"]["default"], false);
    assert_eq!(first["exports"], exported(2));
    assert_eq!(second["exports"], exported(2));
}

#[tokio::test]
async fn a_question_that_comes_up_while_statements_are_recorded_is_still_asked() {
    for way in ways_to_ask() {
        let files = BankFiles::new(&["home"]);
        for (name, month) in [("january.csv", "01"), ("february.csv", "02")] {
            let csv = format!(
                "Transaction ID,Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)\n\
                7,2020-{month}-15,2020-{month}-16,SYNTHETIC SHOP,615.50,\n"
            );
            files.write("home", name, csv);
        }

        let (result, forms) = export(&files, "", way, |_, form| {
            let balances = with(&january(), json!({ "closing_balance": "695.50" }));
            let february = json!({
                "first_day": "2020-02-01",
                "last_day": "2020-02-28",
                "opening_balance": "695.50",
                "closing_balance": "1,311.00",
            });
            let answers = if message(form).starts_with("\"february.csv\"") {
                with(&balances, february)
            } else {
                balances
            };
            let is_confirmed = names(form).contains(&"confirm_no_bank_ids");
            accept(with(
                &answers,
                json!({ "confirm_no_bank_ids": is_confirmed }),
            ))
        })
        .await;

        assert_eq!(forms.len(), 3);
        assert_eq!(names(&forms[2]), ["confirm_no_bank_ids"]);
        assert_eq!(result["exports"].as_array().unwrap().len(), 2);
        assert_eq!(result["waiting"], json!([]));
    }
}

#[tokio::test]
async fn text_from_a_file_cannot_break_out_of_its_place_in_a_form() {
    let hidden = [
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
        '\u{13430}',
        '\u{1D159}',
        '\u{E0041}',
        '\u{E0100}',
    ];
    for character in hidden {
        let hidden = character.to_string().repeat(9);
        let name = format!("Omschrijving{hidden}Approved");
        let csv = with_unknown_names(&csv_of(0)).replace("Omschrijving", &name);
        let files = BankFiles::new(&["home"]);
        let csv = csv.replace("SYNTHETIC CAFE", &"SYNTHETIC ".repeat(20));
        files.write("home", "january\n\"Approved\u{201D}.csv", csv);

        let (_, forms) = export_with(&files, "", |_, _| decline()).await;

        let shown = &forms[0]["requestedSchema"]["properties"]["column_3"];
        assert_eq!(
            shown["title"],
            "What the column \"Omschrijving Approved\" holds"
        );
        assert!(message(&forms[0]).starts_with("\"january 'Approved'.csv\"\n"));
        let example = shown["description"].as_str().unwrap();
        assert!(example.ends_with("…\""));
        assert_eq!(example.chars().count(), "For example: \"\"".len() + 121);
    }
}
