use std::fs;

use rmcp::model::ElicitResult;
use rmcp::service::ClientLifecycleMode;
use serde_json::{Value, json};

use crate::assistant::{Assistant, Owner, accept, cancel, decline, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::mood::Mood;
use crate::shown_forms::{
    export, export_with, exported, january, message, names, ofx_in, with, with_january,
    without_facts,
};
use crate::synthetic_statement::text_of;
use statementproof_made_up_statements::draw_pages;

#[tokio::test]
async fn a_statement_is_read_and_exported_without_a_question() {
    for way in ways_to_ask() {
        let files = with_january(&text_of(0));

        let (result, forms) = export(&files, &[Mood::Careful], way, |_, _| decline()).await;

        assert_eq!(forms, Vec::<Value>::new());
        assert_eq!(
            result,
            json!({
                "exports": exported(2),
                "saved_in": fs::canonicalize(files.folder("outbox")).unwrap(),
                "already_exported": [],
                "waiting": [],
                "pages_to_read": 0,
                "files_not_opened": 0,
                "files_not_pdf": 0,
                "statement_gaps": []
            })
        );
        assert!(ofx_in(&files).contains("<TRNAMT>-615.50"));
    }
}

#[tokio::test]
async fn everything_a_pdf_leaves_open_is_asked_in_one_form() {
    for way in ways_to_ask() {
        let files = with_january(&without_facts(0).replace(" (CAD)", ""));
        let answers = with(&january(), json!({ "currency": "CAD" }));

        let (result, forms) = export(&files, &[Mood::Careful], way, move |_, _| {
            accept(answers.clone())
        })
        .await;

        assert_eq!(result["exports"], exported(2), "{result}");
        assert_eq!(result["waiting"], json!([]));
        assert_eq!(forms.len(), 1);
        let required = [
            "account",
            "first_day",
            "last_day",
            "opening_balance",
            "closing_balance",
            "currency",
        ];
        assert_eq!(forms[0]["requestedSchema"]["required"], json!(required));
        assert_eq!(names(&forms[0])[5..], ["balance_date", "currency"]);
        assert!(message(&forms[0]).starts_with("\"january.pdf\"\n"));
        assert!(ofx_in(&files).contains("<TRNAMT>-615.50"));
    }
}

#[tokio::test]
async fn answers_that_do_not_add_up_are_asked_again() {
    for way in ways_to_ask() {
        let files = with_january(&without_facts(0));
        let wrong = with(&january(), json!({ "closing_balance": "699.57" }));

        let (result, forms) = export(&files, &[Mood::Careful], way, move |shown, _| {
            accept(match shown {
                0 => wrong.clone(),
                1 => with(&january(), json!({ "closing_balance": "much" })),
                _ => january(),
            })
        })
        .await;

        assert_eq!(result["exports"], exported(2));
        assert_eq!(forms.len(), 3);
        assert!(message(&forms[1]).contains("Nothing was saved, because with these answers:"));
        assert!(message(&forms[1]).contains("do not add up"));
        let typed = &forms[1]["requestedSchema"]["properties"];
        assert_eq!(typed["closing_balance"]["default"], "699.57");
        assert_eq!(typed["first_day"]["default"], "2020-01-01");
        assert!(message(&forms[2]).contains("Write a balance such as 1,234.56."));
    }
}

#[tokio::test]
async fn a_form_the_user_skips_changes_nothing_and_holds_nothing_back() {
    for way in ways_to_ask() {
        for (skip, forms_shown) in [(decline as fn() -> ElicitResult, 2), (cancel, 1)] {
            let files = with_january(&without_facts(0));
            files.write("march.pdf", draw_pages(&[without_facts(2)]));
            files.add_month(1);
            let way = way.clone();
            let is_retried = matches!(way, ClientLifecycleMode::Discover { .. });

            let (result, forms) = export(&files, &[Mood::Careful], way, move |_, _| skip()).await;

            assert_eq!(result["exports"].as_array().unwrap().len(), 1);
            assert_eq!(result["exports"][0]["first_day"], "2020-02-01");
            let waiting = json!({
                "causes": [
                    "account_not_found",
                    "period_not_found",
                    "opening_balance_not_found",
                    "closing_balance_not_found",
                    "balance_date_not_found"
                ],
                "first_day": null,
                "last_day": null,
                "question": "not_answered"
            });
            assert_eq!(result["waiting"][0], waiting);
            assert_eq!(result["waiting"].as_array().unwrap().len(), 2);
            assert_eq!(forms.len(), if is_retried { 2 } else { forms_shown });
        }
    }
}

#[tokio::test]
async fn an_accepted_form_without_an_answer_counts_as_skipped() {
    for way in ways_to_ask() {
        let files = with_january(&without_facts(0));

        let (result, forms) = export(&files, &[Mood::Careful], way, |_, _| accept(json!({}))).await;

        assert_eq!(forms.len(), 1);
        assert_eq!(result["waiting"][0]["question"], "not_answered");
        assert_eq!(result["exports"], json!([]));
    }
}

#[tokio::test]
async fn an_assistant_without_forms_says_that_it_cannot_ask() {
    let files = with_january(&without_facts(0));
    let assistant = Assistant::connect(&files.settings("")).await;

    let result = assistant.export(json!({})).await;

    assert_eq!(result["waiting"][0]["question"], "not_possible");
    assert_eq!(result.get("questions"), None);
}

#[tokio::test]
async fn a_pdf_that_ai_read_wrong_can_be_read_again() {
    for way in ways_to_ask() {
        let files = with_january(&text_of(0));
        let readings = [Mood::LeavesOneOut, Mood::Careful];

        let (result, forms) = export(&files, &readings, way, |_, _| {
            accept(json!({ "read_again": true }))
        })
        .await;

        assert_eq!(result["exports"], exported(2));
        assert_eq!(forms.len(), 1);
        assert_eq!(names(&forms[0]), ["read_again"]);
        assert!(message(&forms[0]).contains("- PDF page 1: 2020-01-16, 615.50, as printed"));
    }
}

#[tokio::test]
async fn a_pdf_that_ai_read_wrong_again_is_asked_about_again() {
    for way in ways_to_ask() {
        let printed = text_of(0)
            .replace("|New balance", "")
            .replace("|$699.75", "");
        let files = with_january(&printed);
        let readings = [Mood::LeavesOneOut, Mood::LeavesOneOut, Mood::Careful];

        let (result, forms) = export(&files, &readings, way, |shown, _| {
            let read_again = json!({ "closing_balance": "699.75", "read_again": true });
            match shown {
                0 | 1 => accept(read_again),
                _ => accept(json!({ "closing_balance": "699.75" })),
            }
        })
        .await;

        assert_eq!(result["exports"], exported(2));
        assert_eq!(forms.len(), 3);
        for form in &forms[1..] {
            let questions = &form["requestedSchema"]["properties"];
            assert_eq!(questions["closing_balance"]["default"], "699.75");
        }
        assert_eq!(names(&forms[1]), ["closing_balance", "read_again"]);
        assert_eq!(names(&forms[2]), ["closing_balance"]);
    }
}

#[tokio::test]
async fn a_pdf_that_ai_keeps_reading_wrong_needs_another_model() {
    let files = with_january(&text_of(0));

    let (result, forms) = export_with(&files, &[Mood::LeavesOneOut; 4], |shown, _| match shown {
        0..=3 => accept(json!({ "read_again": true })),
        _ => decline(),
    })
    .await;

    assert_eq!(forms.len(), 5);
    assert!(!message(&forms[3]).contains("Nothing was saved"));
    assert!(message(&forms[4]).contains("already read again several times"));
    assert_eq!(result["waiting"][0]["question"], "not_answered");
}

#[tokio::test]
async fn answers_that_never_fit_do_not_keep_an_export_open_for_ever() {
    let files = with_january(&without_facts(0));
    let wrong = with(&january(), json!({ "closing_balance": "1.00" }));
    let [way, _] = ways_to_ask();

    let owner = Owner::answering_everything(move |shown, _| match shown {
        0..250 => accept(wrong.clone()),
        _ => decline(),
    });
    let configuration = files.settings("");
    let assistant = Assistant::connect_for(owner, &configuration, way).await;

    let result = assistant.export(json!({})).await;

    assert_eq!(assistant.forms().len(), 200);
    assert_eq!(result["waiting"][0]["question"], "not_answered");
}

#[tokio::test]
async fn files_that_no_answer_can_fix_are_named_once_with_what_to_do() {
    for way in ways_to_ask() {
        let files = with_january(&text_of(0));
        files.write("damaged.pdf", "%PDF-1.7 damaged");
        files.write("letter.pdf", draw_pages(&["Dear customer"]));
        files.write("without-text.pdf", draw_pages(&[""]));

        let (result, forms) = export(&files, &[Mood::Careful], way, |_, _| accept(json!({}))).await;

        assert_eq!(result["exports"], exported(2));
        let waiting = result["waiting"].as_array().unwrap();
        let causes: Vec<&Value> = waiting
            .iter()
            .map(|statement| &statement["causes"][0])
            .collect();
        assert_eq!(
            causes,
            ["pdf_unreadable", "pdf_not_a_statement", "pdf_without_text"]
        );
        assert!(
            waiting
                .iter()
                .all(|statement| statement["question"] == "none")
        );
        assert_eq!(forms.len(), 1);
        assert_eq!(names(&forms[0]), Vec::<&str>::new());
        let (_, named) = message(&forms[0]).split_once("\n\n").unwrap();
        assert_eq!(
            named,
            "- \"damaged.pdf\": StatementProof cannot read this PDF. Download it from your bank \
            again.\n\
            - \"letter.pdf\": This PDF does not look like a credit card statement. StatementProof \
            reads only credit card statements.\n\
            - \"without-text.pdf\": This PDF shows neither text nor a scanned page. Download it \
            from your bank again."
        );
    }
}

#[tokio::test]
async fn a_problem_that_comes_up_while_statements_are_recorded_is_named() {
    for way in ways_to_ask() {
        let files = with_january(&text_of(0));
        let overlapping = text_of(0)
            .replace("Jan 1, 2020 – Jan 28, 2020", "Jan 2, 2020 – Jan 29, 2020")
            .replace("SYNTHETIC SHOP", "ANOTHER SHOP");
        files.write("overlapping.pdf", draw_pages(&[overlapping]));

        let (result, forms) = export(&files, &[Mood::Careful], way, |_, _| accept(json!({}))).await;

        assert_eq!(result["exports"], exported(2));
        let causes = &result["waiting"][0]["causes"];
        assert_eq!(*causes, json!(["overlaps_another_statement"]));
        assert_eq!(forms.len(), 1);
        assert!(message(&forms[0]).contains("- \"overlapping.pdf\": The statement shares days"));
    }
}

#[tokio::test]
async fn a_long_list_of_files_that_no_answer_can_fix_is_shortened() {
    let files = BankFiles::new();
    for number in 0..25 {
        let damaged = format!("%PDF-1.7 damaged {number}");
        files.write(&format!("{number}.pdf"), damaged);
    }
    let [way, _] = ways_to_ask();

    let (result, forms) = export(&files, &[], way, |_, _| accept(json!({}))).await;

    assert_eq!(result["waiting"].as_array().unwrap().len(), 25);
    let (_, list) = message(&forms[0]).split_once("\n\n").unwrap();
    assert_eq!(list.lines().count(), 21);
    assert!(list.ends_with("- 5 more"));
}
