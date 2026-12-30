use serde_json::json;

use crate::assistant::{accept, decline};
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::shown_forms::{
    STATEMENT, export_with, exported, january, message, names, with, with_csv,
};
use crate::synthetic_statement::csv_of;
use statementproof_pdf_drawing::draw_pages;

fn with_pdf(pages: &[&str]) -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.pdf", draw_pages(pages));
    files
}

#[tokio::test]
async fn both_printed_values_are_shown_and_the_right_one_can_be_chosen() {
    let files = with_pdf(&[STATEMENT, "New balance|$1,699.75"]);
    files.write("home", "january.csv", csv_of(0));

    let (result, forms) = export_with(&files, "", |shown, _| {
        accept(match shown {
            0 => json!({ "closing_balance": "1,699.75", "opening_balance": "1,080.00" }),
            _ => json!({ "closing_balance": "699.75" }),
        })
    })
    .await;

    assert_eq!(forms.len(), 2);
    assert_eq!(names(&forms[0]), ["closing_balance"]);
    assert!(message(&forms[0]).contains("The PDF shows several closing balances."));
    let question = &forms[0]["requestedSchema"]["properties"]["closing_balance"];
    let hint = question["description"].as_str().unwrap();
    assert!(hint.contains("699.75 on page 1 and 1,699.75 on page 2"));
    assert!(message(&forms[1]).contains("do not add up"));
    assert_eq!(result["exports"], exported(2));
}

#[tokio::test]
async fn only_the_first_ten_printed_values_are_shown() {
    for (accounts, kind, hint) in [
        (10, "enum", None),
        (
            12,
            "string",
            Some("1008 on page 1 and 1009 on page 1 and 2 more. "),
        ),
    ] {
        let numbers =
            (1000..1000 + accounts).map(|digits| format!("Account number: **** {digits}\n"));
        let printed = STATEMENT.replace(
            "Account number: **** **** **** 1234\n",
            &numbers.collect::<String>(),
        );
        let files = with_pdf(&[&printed]);
        files.write("home", "january.csv", csv_of(0));

        let (result, forms) =
            export_with(&files, "", |_, _| accept(json!({ "account": "1003" }))).await;

        let question = &forms[0]["requestedSchema"]["properties"]["account"];
        assert_eq!(question["oneOf"].is_array(), kind == "enum", "{question}");
        let shown = question["description"].as_str();
        assert_eq!(shown.is_some(), hint.is_some());
        assert!(
            shown
                .unwrap_or_default()
                .ends_with(hint.unwrap_or_default()),
            "{question}"
        );
        assert_eq!(result["exports"], exported(2));
    }
}

#[tokio::test]
async fn a_pdf_alone_is_only_asked_about_what_it_does_not_say() {
    let printed = STATEMENT
        .replace("|New balance", "")
        .replace("|$699.75", "");
    let files = with_pdf(&[&printed]);
    let ollama = FakeOllama::start(Mood::Right);

    let (result, forms) = export_with(&files, &ollama.settings(), |shown, _| {
        let balance = if shown == 0 { "1.00" } else { "699.75" };
        accept(json!({ "closing_balance": balance }))
    })
    .await;

    assert_eq!(forms.len(), 2);
    assert_eq!(names(&forms[0]), ["closing_balance"]);
    assert!(message(&forms[1]).contains("do not add up"));
    assert_eq!(result["exports"], exported(2));
    assert_eq!(ollama.questions_asked(), 1);
}

#[tokio::test]
async fn the_date_of_the_balance_may_stay_empty_when_the_period_is_asked() {
    let without_period = STATEMENT
        .replace("Statement period: Jan 1, 2020 – Jan 28, 2020\n", "")
        .replace("Jan 3|Jan 4|", "2020-01-03|2020-01-04|")
        .replace("Jan 15|Jan 16|", "2020-01-15|2020-01-16|");
    let two_dates = STATEMENT.to_owned()
        + "\nNew balance as of Jan 26, 2020||$699.75\nNew balance as of Jan 27, 2020||$699.75";
    for (printed, asked, required) in [
        (
            without_period,
            vec!["first_day", "last_day", "balance_date"],
            json!(["first_day", "last_day"]),
        ),
        (two_dates, vec!["balance_date"], json!(["balance_date"])),
    ] {
        let files = with_pdf(&[&printed]);
        files.write("home", "january.csv", csv_of(0));

        let (result, forms) = export_with(&files, "", move |_, form| {
            let is_period_asked = names(form).contains(&"first_day");
            accept(if is_period_asked {
                json!({ "first_day": "2020-01-01", "last_day": "2020-01-28" })
            } else {
                json!({ "balance_date": "2020-01-27" })
            })
        })
        .await;

        assert_eq!(names(&forms[0]), asked);
        assert_eq!(forms[0]["requestedSchema"]["required"], required);
        assert_eq!(result["exports"], exported(2));
    }
}

#[tokio::test]
async fn a_currency_the_pdf_leaves_open_is_asked() {
    let unnamed = STATEMENT.replace(" (CAD)", "");
    let two_named = STATEMENT.replace("$80.00|$699.75|", "USD 80.00|CAD 699.75|");
    for (printed, reason) in [
        (unnamed, "No file names the currency."),
        (two_named, "The PDF names several currencies."),
    ] {
        let files = with_pdf(&[&printed]);
        let ollama = FakeOllama::start(Mood::Right);

        let (result, forms) = export_with(&files, &ollama.settings(), |_, _| {
            accept(json!({ "currency": "CAD" }))
        })
        .await;

        assert_eq!(names(&forms[0]), ["currency"]);
        assert!(message(&forms[0]).contains(reason));
        assert_eq!(result["exports"], exported(2));
    }
}

#[tokio::test]
async fn a_transaction_that_differs_is_shown_without_a_way_to_approve_it() {
    let kiosk = "\nJan 20|Jan 20|SYNTHETIC KIOSK|$9.00\nJan 21|Jan 21|SYNTHETIC KIOSK|$9.00";
    let files = with_pdf(&[&(STATEMENT.replace("699.75", "717.75") + kiosk)]);
    let csv = csv_of(0).replace("SYNTHETIC CAFE,4.25", "SYNTHETIC CAFE,4.52");
    let kiosk = "2020-01-20,2020-01-20,SYNTHETIC KIOSK,9.00,\n\
        2020-01-21,2020-01-21,SYNTHETIC KIOSK,9.00,\n";
    files.write("home", "january.csv", csv + kiosk);

    let (result, forms) = export_with(&files, "", |_, _| accept(january())).await;

    assert_eq!(forms.len(), 1);
    assert_eq!(names(&forms[0]), Vec::<&str>::new());
    let shown = message(&forms[0]);
    assert!(shown.contains("The CSV has a transaction that the PDF does not show."));
    assert!(shown.contains("- CSV line 2: 2020-01-04, -4.52, \"SYNTHETIC CAFE\""));
    assert!(shown.contains("- PDF page 1: 2020-01-04, 4.25, as printed on the statement"));
    assert_eq!(result["exports"], json!([]));
    assert_eq!(result["waiting"][0]["question"], "none");
}

#[tokio::test]
async fn a_transaction_that_ai_could_not_date_is_named() {
    let printed = STATEMENT.replace("Jan 4|", "soon|");
    let files = with_pdf(&[&printed]);
    let ollama = FakeOllama::start(Mood::Right);

    let (result, forms) = export_with(&files, &ollama.settings(), |_, _| decline()).await;

    let shown = message(&forms[0]);
    assert!(shown.contains("The date or the amount of a transaction read by AI is not clear."));
    assert!(shown.contains("- Read by AI, number 1: "), "{shown}");
    assert_eq!(result["exports"], json!([]));
}

#[tokio::test]
async fn an_answer_never_reaches_a_file_that_changed_meanwhile() {
    let files = with_csv(&csv_of(0));
    let changed = files.folder("home", "statements").join("january.csv");

    let (result, forms) = export_with(&files, "", move |shown, _| {
        if shown > 0 {
            return decline();
        }
        std::fs::write(&changed, csv_of(0).replace("615.50", "614.50")).unwrap();
        accept(with(&january(), json!({ "closing_balance": "698.75" })))
    })
    .await;

    assert_eq!(forms.len(), 2);
    assert!(!message(&forms[1]).contains("Nothing was saved"));
    assert_eq!(result["exports"], json!([]));
}

#[tokio::test]
async fn an_answer_that_cannot_be_read_names_what_to_write() {
    for (answer, reason) in [
        (json!({ "account": "123" }), "Write the last four digits"),
        (json!({ "account": "12a4" }), "Write the last four digits"),
        (json!({ "account": "51234" }), "Write the last four digits"),
        (
            json!({ "first_day": "2020-01-01" }),
            "needs a first and a last day",
        ),
        (
            json!({ "first_day": "2020-01-28", "last_day": "2020-01-01" }),
            "The first day is after the last day.",
        ),
        (
            json!({ "last_day": "2020-02-31" }),
            "Write a date such as 2026-01-31.",
        ),
        (
            json!({ "csv_currency": "XXX" }),
            "Choose a currency from the list.",
        ),
        (
            json!({ "date_order": "guess" }),
            "Choose the order of day and month.",
        ),
    ] {
        let files = with_csv("Date,Description,Amount\n03/01/2020,SYNTHETIC CAFE,4.25\n");

        let (result, forms) = export_with(&files, "", move |shown, _| match shown {
            0 => accept(answer.clone()),
            _ => decline(),
        })
        .await;

        let shown = message(&forms[1]);
        assert!(shown.contains(&format!("Nothing was saved. {reason}")) || shown.contains(reason));
        assert_eq!(result["exports"], json!([]));
    }
}
