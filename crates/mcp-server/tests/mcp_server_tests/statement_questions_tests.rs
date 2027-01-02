use serde_json::json;

use crate::assistant::{accept, decline};
use crate::bank_files::BankFiles;
use crate::mood::Mood;
use crate::shown_forms::{
    export_with, exported, january, message, names, read_and_export, with, with_january,
    without_facts,
};
use crate::synthetic_statement::text_of;
use statementproof_made_up_statements::draw_pages;

#[tokio::test]
async fn both_printed_values_are_shown_and_the_right_one_can_be_chosen() {
    let files = BankFiles::new();
    let pages = draw_pages(&[&*text_of(0), "New balance|$1,699.75"]);
    files.write("january.pdf", pages);

    let (result, forms) = read_and_export(&files, |shown, _| {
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
        let files = with_january(&text_of(0).replace(
            "Account number: **** **** **** 1234\n",
            &numbers.collect::<String>(),
        ));

        let (result, forms) =
            read_and_export(&files, |_, _| accept(json!({ "account": "1003" }))).await;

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
async fn a_statement_is_only_asked_about_what_it_does_not_say() {
    let printed = text_of(0)
        .replace("|New balance", "")
        .replace("|$699.75", "");
    let files = with_january(&printed);

    let (result, forms) = read_and_export(&files, |shown, _| {
        let balance = if shown == 0 { "1.00" } else { "699.75" };
        accept(json!({ "closing_balance": balance }))
    })
    .await;

    assert_eq!(forms.len(), 2);
    assert_eq!(names(&forms[0]), ["closing_balance"]);
    assert!(message(&forms[1]).contains("do not add up"));
    assert_eq!(result["exports"], exported(2));
}

#[tokio::test]
async fn the_date_of_the_balance_may_stay_empty_when_the_period_is_asked() {
    let without_period = text_of(0)
        .replace("Statement period: Jan 1, 2020 – Jan 28, 2020\n", "")
        .replace("Jan 3|Jan 4|", "2020-01-03|2020-01-04|")
        .replace("Jan 15|Jan 16|", "2020-01-15|2020-01-16|");
    let two_dates = text_of(0)
        + "\nNew balance as of Jan 26, 2020||$699.75\nNew balance as of Jan 27, 2020||$699.75";
    for (printed, asked, required) in [
        (
            without_period,
            vec!["first_day", "last_day", "balance_date"],
            json!(["first_day", "last_day"]),
        ),
        (two_dates, vec!["balance_date"], json!(["balance_date"])),
    ] {
        let files = with_january(&printed);

        let (result, forms) = read_and_export(&files, move |_, form| {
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
    let unnamed = text_of(0).replace(" (CAD)", "");
    let two_named = text_of(0).replace("$80.00|$699.75|", "USD 80.00|CAD 699.75|");
    for (printed, reason) in [
        (unnamed, "The PDF does not name the currency."),
        (two_named, "The PDF names several currencies."),
    ] {
        let files = with_january(&printed);

        let (result, forms) =
            read_and_export(&files, |_, _| accept(json!({ "currency": "CAD" }))).await;

        assert_eq!(names(&forms[0]), ["currency"]);
        assert!(message(&forms[0]).contains(reason));
        assert_eq!(result["exports"], exported(2));
    }
}

#[tokio::test]
async fn the_currency_of_a_card_is_asked_once_for_all_its_statements() {
    let files = BankFiles::new();
    for month in 0..3 {
        let unnamed = text_of(month).replace(" (CAD)", "");
        files.write(&format!("{month}.pdf"), draw_pages(&[unnamed]));
    }
    let answer = |_, _: &_| accept(json!({ "currency": "CAD" }));

    let (result, forms) = export_with(&files, &[Mood::Careful; 3], answer).await;

    assert_eq!(forms.len(), 1, "{forms:?}");
    let question = &forms[0]["requestedSchema"]["properties"]["currency"];
    let hint = question["description"].as_str().unwrap();
    assert!(hint.contains("every statement of this card"), "{hint}");
    assert_eq!(result["exports"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn a_transaction_that_ai_could_not_date_is_named() {
    let files = with_january(&text_of(0).replace("Jan 4|", "soon|"));

    let (result, forms) = read_and_export(&files, |_, _| decline()).await;

    let shown = message(&forms[0]);
    assert!(shown.contains("The date or the amount of a transaction read by AI is not clear."));
    assert!(shown.contains("- Read by AI, number 1: "), "{shown}");
    assert_eq!(result["exports"], json!([]));
}

#[tokio::test]
async fn an_answer_never_reaches_a_file_that_changed_meanwhile() {
    let files = with_january(&without_facts(0));
    let changed = files.folder("statements").join("january.pdf");

    let readings = [Mood::Careful; 2];
    let (result, forms) = export_with(&files, &readings, move |shown, _| {
        if shown > 0 {
            return decline();
        }
        let text = without_facts(0).replace("615.50", "614.50");
        std::fs::write(&changed, draw_pages(&[text])).unwrap();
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
            json!({ "currency": "XXX" }),
            "Choose a currency from the list.",
        ),
    ] {
        let files = with_january(&without_facts(0).replace(" (CAD)", ""));

        let (result, forms) = read_and_export(&files, move |shown, _| match shown {
            0 => accept(answer.clone()),
            _ => decline(),
        })
        .await;

        let shown = message(&forms[1]);
        assert!(
            shown.contains(&format!("Nothing was saved. {reason}")) || shown.contains(reason),
            "{shown}"
        );
        assert_eq!(result["exports"], json!([]));
    }
}
