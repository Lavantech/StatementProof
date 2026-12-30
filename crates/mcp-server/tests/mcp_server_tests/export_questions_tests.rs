use std::sync::Arc;

use rmcp::model::ElicitResult;
use rmcp::service::ClientLifecycleMode;
use serde_json::{Value, json};

use crate::assistant::{Assistant, Owner, accept, cancel, decline, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood, with_unknown_names};
use crate::shown_forms::{
    STATEMENT, export, exported, january, message, names, ofx_in, with, with_csv,
};
use crate::synthetic_statement::{csv_of, pdf_of};
use statementproof_pdf_drawing::draw_pages;

const IN_WORDS: &str = "[assistant]\nmay_pass_answers = true";
const PURCHASES_POSITIVE: &str = "\
Date,Description,Amount
13/01/2020,SYNTHETIC CAFE,4.25
15/01/2020,SYNTHETIC SHOP,615.50
20/01/2020,SYNTHETIC PAYMENT,-100.00
";
const PURCHASES_NEGATIVE: &str = "\
Date,Description,Amount
13/01/2020,SYNTHETIC CAFE,-4.25
15/01/2020,SYNTHETIC SHOP,-615.50
20/01/2020,SYNTHETIC PAYMENT,100.00
";

#[tokio::test]
async fn a_csv_with_its_pdf_is_exported_without_a_question() {
    for way in ways_to_ask() {
        let files = BankFiles::new(&["home"]);
        files.add_month("home", 0);

        let (result, forms) = export(&files, "", way, |_, _| decline()).await;

        assert_eq!(forms, Vec::<Value>::new());
        assert_eq!(
            result,
            json!({
                "workspace": "home",
                "state": "finished",
                "stopped_by": null,
                "exports": exported(2),
                "waiting": [],
                "rows_left_out": [],
                "files_not_opened": 0,
                "statement_gaps": []
            })
        );
    }
}

#[tokio::test]
async fn a_csv_alone_needs_one_form() {
    for way in ways_to_ask() {
        let files = with_csv(&csv_of(0));

        let (result, forms) = export(&files, "", way, |_, _| accept(january())).await;

        assert_eq!(result["exports"], exported(2));
        assert_eq!(result["waiting"], json!([]));
        assert_eq!(forms.len(), 1);
        let asked = [
            "account",
            "first_day",
            "last_day",
            "opening_balance",
            "closing_balance",
        ];
        assert_eq!(names(&forms[0]), asked);
        assert_eq!(forms[0]["requestedSchema"]["required"], json!(asked));
        assert!(message(&forms[0]).starts_with("january.csv\n"));
        assert!(ofx_in(&files).contains("<TRNAMT>-615.50"));
    }
}

#[tokio::test]
async fn a_pdf_alone_is_read_by_ai_without_a_question() {
    let ollama = FakeOllama::start(Mood::Right);
    for way in ways_to_ask() {
        let files = BankFiles::new(&["home"]);
        files.write("home", "january.pdf", pdf_of(0));

        let (result, forms) = export(&files, &ollama.settings(), way, |_, _| decline()).await;

        assert_eq!(result["exports"], exported(2));
        assert_eq!(forms, Vec::<Value>::new());
    }
}

#[tokio::test]
async fn everything_a_csv_leaves_open_is_asked_in_the_same_form() {
    for csv in [PURCHASES_POSITIVE, PURCHASES_NEGATIVE] {
        for way in ways_to_ask() {
            let files = with_csv(csv);
            let answers = with(
                &january(),
                json!({ "csv_currency": "CAD", "closing_balance": "599.75" }),
            );

            let (result, forms) =
                export(&files, "", way, move |_, _| accept(answers.clone())).await;

            assert_eq!(result["exports"], exported(3), "{result}");
            assert_eq!(forms.len(), 1);
            assert_eq!(names(&forms[0])[..2], ["csv_currency", "account"]);
            let ofx = ofx_in(&files);
            for amount in ["-4.25", "-615.50", "100.00"] {
                assert!(ofx.contains(&format!("<TRNAMT>{amount}")), "{ofx}");
            }
        }
    }
}

#[tokio::test]
async fn the_direction_is_asked_only_when_the_balances_do_not_prove_it() {
    let csv = "Date,Description,Amount (CAD)\n\
        2020-01-13,SYNTHETIC SHOP,50.00\n\
        2020-01-20,SYNTHETIC REFUND,-50.00\n";
    for (sign, amount) in [("positive", "-50.00"), ("negative", "50.00")] {
        for way in ways_to_ask() {
            let files = with_csv(csv);
            let balances = with(&january(), json!({ "closing_balance": "80.00" }));

            let (result, forms) = export(&files, "", way, move |shown, _| {
                accept(match shown {
                    0 => balances.clone(),
                    _ => with(&balances, json!({ "purchase_sign": sign })),
                })
            })
            .await;

            assert_eq!(result["exports"], exported(2));
            assert_eq!(forms.len(), 2);
            assert!(!names(&forms[0]).contains(&"purchase_sign"));
            assert_eq!(names(&forms[1])[5..], ["purchase_sign"]);
            assert!(message(&forms[1]).contains("- 2020-01-13, SYNTHETIC SHOP, 50.00"));
            let ofx = ofx_in(&files);
            let (_, shop) = ofx.split_once("<TRNAMT>").unwrap();
            assert!(shop.starts_with(amount), "{ofx}");
        }
    }
}

#[tokio::test]
async fn answers_that_do_not_add_up_are_asked_again() {
    for way in ways_to_ask() {
        let files = with_csv(&csv_of(0));
        let wrong = with(&january(), json!({ "closing_balance": "699.57" }));

        let (result, forms) = export(&files, "", way, move |shown, _| {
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
            let files = with_csv(&csv_of(0));
            files.write("home", "march.csv", csv_of(2));
            files.add_month("home", 1);
            let way = way.clone();
            let is_retried = matches!(way, ClientLifecycleMode::Discover { .. });

            let (result, forms) = export(&files, "", way, move |_, _| skip()).await;

            assert_eq!(result["exports"].as_array().unwrap().len(), 1);
            assert_eq!(result["exports"][0]["first_day"], "2020-02-01");
            let waiting = json!({
                "causes": ["pdf_missing"],
                "first_day": "2020-01-04",
                "last_day": "2020-01-16",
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
        let files = with_csv(&csv_of(0));

        let (result, forms) = export(&files, "", way, |_, _| accept(json!({}))).await;

        assert_eq!(forms.len(), 1);
        assert_eq!(result["waiting"][0]["question"], "not_answered");
        assert_eq!(result["exports"], json!([]));
    }
}

#[tokio::test]
async fn an_assistant_without_forms_says_that_it_cannot_ask() {
    let files = with_csv(&csv_of(0));
    let assistant = Assistant::connect(&files.settings("home", "")).await;

    let result = assistant.ask("export_statements", json!({})).await;

    assert_eq!(result["waiting"][0]["question"], "not_possible");
    assert_eq!(result.get("questions"), None);
}

#[tokio::test]
async fn a_csv_that_may_belong_to_a_pdf_is_understood_first() {
    for way in ways_to_ask() {
        let files = BankFiles::new(&["home"]);
        files.write("home", "january.csv", with_unknown_names(&csv_of(0)));
        files.write("home", "january.pdf", pdf_of(0));
        let columns = json!({
            "column_1": "transaction_date",
            "column_2": "posting_date",
            "column_3": "description",
            "column_4": "debit",
            "column_5": "credit",
        });

        let (result, forms) = export(&files, "", way, move |_, _| accept(columns.clone())).await;

        assert_eq!(result["exports"], exported(2), "{result}");
        assert_eq!(forms.len(), 1);
        assert_eq!(names(&forms[0]).len(), 5);
        let shop = &forms[0]["requestedSchema"]["properties"]["column_3"];
        assert_eq!(shop["title"], "What the column Omschrijving holds");
        assert_eq!(shop["description"], "For example: SYNTHETIC CAFE");
        assert_eq!(shop["default"], "not_used");
    }
}

#[tokio::test]
async fn a_pdf_that_ai_read_wrong_can_be_read_again() {
    for way in ways_to_ask() {
        let files = BankFiles::new(&["home"]);
        files.write("home", "january.pdf", pdf_of(0));
        let ollama = Arc::new(FakeOllama::start(Mood::LeavesOneOut));
        let model = Arc::clone(&ollama);

        let (result, forms) = export(&files, &ollama.settings(), way, move |_, _| {
            model.set(Mood::Right);
            accept(json!({ "read_again": true }))
        })
        .await;

        assert_eq!(result["exports"], exported(2));
        assert_eq!(forms.len(), 1);
        assert_eq!(names(&forms[0]), ["read_again"]);
        assert!(message(&forms[0]).contains("- PDF page 1: 2020-01-16, as printed"));
        assert_eq!(ollama.questions_asked(), 2);
    }
}

#[tokio::test]
async fn a_pdf_that_ai_read_wrong_again_is_asked_about_again() {
    for way in ways_to_ask() {
        let printed = STATEMENT
            .replace("|New balance", "")
            .replace("|$699.75", "");
        let files = BankFiles::new(&["home"]);
        files.write("home", "january.pdf", draw_pages(&[&printed]));
        let ollama = Arc::new(FakeOllama::start(Mood::LeavesOneOut));
        let model = Arc::clone(&ollama);

        let (result, forms) = export(&files, &ollama.settings(), way, move |shown, _| {
            let read_again = json!({ "closing_balance": "699.75", "read_again": true });
            match shown {
                0 => accept(read_again),
                1 => {
                    model.set(Mood::Right);
                    accept(read_again)
                }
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
        assert_eq!(ollama.questions_asked(), 3);
    }
}

#[tokio::test]
async fn answers_that_never_fit_do_not_keep_an_export_open_for_ever() {
    let files = with_csv(&csv_of(0));
    let wrong = with(&january(), json!({ "closing_balance": "1.00" }));
    let [way, _] = ways_to_ask();

    let owner = Owner::answering_everything(move |shown, _| match shown {
        0..250 => accept(wrong.clone()),
        _ => decline(),
    });
    let assistant = Assistant::connect_for(owner, &files.settings("home", ""), way).await;

    let result = assistant.ask("export_statements", json!({})).await;

    assert_eq!(assistant.forms().len(), 200);
    assert_eq!(result["waiting"][0]["question"], "not_answered");
}

#[tokio::test]
async fn a_problem_with_the_model_is_reported_and_tried_again_by_the_next_export() {
    for (mood, cause, tries) in [
        (Mood::Invents, "ai_answer_unusable", 2),
        (Mood::Busy, "ai_unavailable", 1),
    ] {
        let files = BankFiles::new(&["home"]);
        files.write("home", "january.pdf", pdf_of(0));
        let ollama = FakeOllama::start(mood);
        let configuration = files.settings("home", &ollama.settings());
        let [way, _] = ways_to_ask();
        let owner = Owner::answering(|_, _| decline());
        let assistant = Assistant::connect_for(owner, &configuration, way).await;

        let failed = assistant.ask("export_statements", json!({})).await;
        assert_eq!(ollama.questions_asked(), tries);
        ollama.set(Mood::Right);
        let result = assistant.ask("export_statements", json!({})).await;

        assert_eq!(failed["exports"], json!([]));
        assert_eq!(failed["waiting"][0]["causes"], json!([cause]));
        assert_eq!(failed["waiting"][0]["question"], "none");
        assert_eq!(result["exports"], exported(2));
        assert_eq!(assistant.forms(), Vec::<Value>::new());
        assert_eq!(ollama.questions_asked(), tries + 1);
    }
}

#[tokio::test]
async fn an_export_that_takes_long_is_continued_by_the_next_call() {
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.pdf", pdf_of(0));
    let ollama = FakeOllama::start(Mood::Right);
    let configuration = files.settings("home", &ollama.settings());
    let assistant = Assistant::connect_impatiently(&configuration).await;

    let unanswered = ollama.hold_answers();
    let first = assistant.ask("export_statements", json!({})).await;
    drop(unanswered);
    assistant.finish_job().await;
    let second = assistant.ask("export_statements", json!({})).await;

    assert_eq!(first["state"], "running");
    assert_eq!(first["exports"], json!([]));
    assert_eq!(second["state"], "finished");
    assert_eq!(second["exports"], exported(2));
    assert_eq!(ollama.questions_asked(), 1);
}

#[tokio::test]
async fn questions_are_asked_in_words_only_when_the_owner_allows_it() {
    let files = with_csv(&csv_of(0));
    let configuration = files.settings("home", IN_WORDS);
    let assistant = Assistant::connect(&configuration).await;

    let asked = assistant.ask("export_statements", json!({})).await;
    let question = &asked["questions"][0];
    let id = question["question_id"].clone();
    assert_eq!(asked["waiting"][0]["question"], "open");
    let names: Vec<&Value> = question["ask_for"]
        .as_array()
        .unwrap()
        .iter()
        .map(|question| &question["name"])
        .collect();
    assert_eq!(names[..2], ["account", "first_day"]);

    let wrong = with(&january(), json!({ "closing_balance": "1.00" }));
    let answers = json!({ "question_id": id, "answers": wrong });
    let refused = assistant.ask("answer_questions", answers).await;
    let again = &refused["questions"][0];
    assert!(again["about"].as_str().unwrap().contains("do not add up"));
    assert_eq!(refused["exports"], json!([]));

    let answers = json!({ "question_id": again["question_id"], "answers": january() });
    let result = assistant.ask("answer_questions", answers).await;
    assert_eq!(result["exports"], exported(2));
    assert_eq!(result.get("questions"), None);
}

#[tokio::test]
async fn questions_in_words_hold_no_transaction() {
    let files = with_csv(&with_unknown_names(&csv_of(0)));
    let february = csv_of(1) + "2020-02-20,soon,SYNTHETIC EXTRA,1.00,\n";
    files.write("home", "february.csv", february);
    let configuration = files.settings("home", IN_WORDS);
    let assistant = Assistant::connect(&configuration).await;
    let asked = assistant.ask("export_statements", json!({})).await;
    let days = json!({ "first_day": "2020-02-01", "last_day": "2020-02-28" });
    let mut results = vec![asked.clone()];

    for question in asked["questions"].as_array().unwrap() {
        let answers = with(&january(), days.clone());
        let answers = json!({ "question_id": question["question_id"], "answers": answers });
        results.push(assistant.ask("answer_questions", answers).await);
    }

    assert_eq!(results.len(), 3);
    let seen = json!(results).to_string();
    assert!(seen.contains("Omschrijving") && seen.contains("cannot be read as a transaction"));
    assert!(!seen.contains("SYNTHETIC"), "{seen}");
}

#[tokio::test]
async fn a_file_that_no_answer_can_fix_is_named_once() {
    for way in ways_to_ask() {
        let files = BankFiles::new(&["home"]);
        files.add_month("home", 0);
        files.write("home", "damaged.pdf", "%PDF-1.7 damaged");

        let (result, forms) = export(&files, "", way, |_, _| accept(json!({}))).await;

        assert_eq!(result["exports"], exported(2));
        assert_eq!(result["waiting"][0]["causes"], json!(["source_unreadable"]));
        assert_eq!(result["waiting"][0]["question"], "none");
        assert_eq!(forms.len(), 1);
        assert_eq!(names(&forms[0]), Vec::<&str>::new());
        assert!(
            message(&forms[0]).contains("- damaged.pdf: StatementProof cannot read this file.")
        );
    }
}

#[tokio::test]
async fn a_long_list_of_files_that_no_answer_can_fix_is_shortened() {
    let files = BankFiles::new(&["home"]);
    for number in 0..25 {
        let damaged = format!("%PDF-1.7 damaged {number}");
        files.write("home", &format!("{number}.pdf"), damaged);
    }
    let [way, _] = ways_to_ask();

    let (result, forms) = export(&files, "", way, |_, _| accept(json!({}))).await;

    assert_eq!(result["waiting"].as_array().unwrap().len(), 25);
    let (_, list) = message(&forms[0]).split_once("\n\n").unwrap();
    assert_eq!(list.lines().count(), 21);
    assert!(list.ends_with("- and 5 more"));
}
