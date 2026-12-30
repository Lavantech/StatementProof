use std::time::Duration;

use serde_json::{Value, json};
use tokio::join;
use tokio::time::sleep;

use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::shown_forms::{exported, january, with, with_january, without_facts};
use crate::synthetic_statement::{pdf_of, text_of};
use statementproof_pdf_drawing::draw_pages;

const SHORT_WHILE: Duration = Duration::from_millis(200);
const IN_WORDS: &str = "[assistant]\nmay_pass_answers = true";

async fn assistant_for(files: &BankFiles, ollama: &FakeOllama) -> Assistant {
    let settings = format!("{}{IN_WORDS}", ollama.settings());
    Assistant::connect(&files.settings("home", &settings)).await
}

async fn pass_on(assistant: &Assistant, asked: &Value, answers: Value) -> Value {
    let question = &asked["questions"][0]["question_id"];
    let request = json!({ "question_id": question, "answers": answers });
    assistant.ask("answer_questions", request).await
}

fn names(asked: &Value) -> Vec<&str> {
    let questions = asked["questions"][0]["ask_for"].as_array().unwrap();
    let names = questions.iter().map(|question| question["name"].as_str());
    names.collect::<Option<_>>().unwrap()
}

#[tokio::test]
async fn questions_are_asked_in_words_only_when_the_owner_allows_it() {
    let files = with_january(&without_facts(0));
    let ollama = FakeOllama::start(Mood::Right);
    let assistant = assistant_for(&files, &ollama).await;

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
async fn an_answer_given_while_a_job_runs_is_exported_by_the_same_call() {
    let ollama = FakeOllama::start(Mood::Right);
    let files = with_january(&without_facts(0));
    let assistant = assistant_for(&files, &ollama).await;
    let asked = assistant.ask("export_statements", json!({})).await;
    let answers = json!({
        "question_id": asked["questions"][0]["question_id"],
        "answers": january(),
    });
    files.write("home", "february.pdf", pdf_of(1));
    let unanswered = ollama.hold_answers();
    assistant.ask("process_statements", json!({})).await;

    let (result, ()) = join!(assistant.ask("answer_questions", answers), async {
        sleep(SHORT_WHILE).await;
        drop(unanswered);
    });

    assert_eq!(result["state"], "finished");
    assert_eq!(result["waiting"], json!([]));
    assert_eq!(result["exports"].as_array().unwrap().len(), 2, "{result}");
}

#[tokio::test]
async fn questions_in_words_hold_no_transaction() {
    let files = with_january(&without_facts(0));
    let undated = without_facts(1) + "\nFeb 20|soon|SYNTHETIC EXTRA|$1.00";
    files.write("home", "february.pdf", draw_pages(&[undated]));
    let ollama = FakeOllama::start(Mood::Right);
    let assistant = assistant_for(&files, &ollama).await;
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
    assert!(
        seen.contains("a transaction read by AI is not clear"),
        "{seen}"
    );
    assert!(!seen.contains("SYNTHETIC"), "{seen}");
}

#[tokio::test]
async fn an_answer_to_a_question_nobody_asked_is_not_used() {
    let refunded = without_facts(0)
        .replace("CAFE|$4.25", "REFUND|$50.00")
        .replace("615.50", "50.00");
    let files = with_january(&refunded);
    let ollama = FakeOllama::start(Mood::Right);
    let assistant = assistant_for(&files, &ollama).await;
    let answers = with(
        &january(),
        json!({ "closing_balance": "80.00", "confirm_direction": "true" }),
    );

    let first = assistant.ask("export_statements", json!({})).await;
    let second = pass_on(&assistant, &first, answers.clone()).await;
    let third = pass_on(&assistant, &second, answers).await;

    assert!(!names(&first).contains(&"confirm_direction"));
    assert_eq!(second["exports"], json!([]));
    assert!(names(&second).contains(&"confirm_direction"));
    assert_eq!(third["exports"], exported(2));
}

#[tokio::test]
async fn an_answer_counts_only_after_this_program_asked() {
    let files = with_january(&without_facts(0));
    let ollama = FakeOllama::start(Mood::Right);
    let earlier = assistant_for(&files, &ollama).await;
    let asked = earlier.ask("export_statements", json!({})).await;
    earlier.leave().await.unwrap();
    let assistant = assistant_for(&files, &ollama).await;

    let unasked = pass_on(&assistant, &asked, january()).await;
    let answered = pass_on(&assistant, &unasked, january()).await;

    assert_eq!(unasked["exports"], json!([]));
    assert_eq!(unasked["questions"], asked["questions"]);
    assert_eq!(answered["exports"], exported(2));
}

#[tokio::test]
async fn a_long_answer_is_not_repeated_after_another_reading() {
    let printed = text_of(0)
        .replace("Account number: **** **** **** 1234\n", "")
        .replace("Previous balance|", "")
        .replace("$80.00|", "");
    let files = with_january(&printed);
    let ollama = FakeOllama::start(Mood::LeavesOneOut);
    let assistant = assistant_for(&files, &ollama).await;
    let asked = assistant.ask("export_statements", json!({})).await;
    assert!(names(&asked).contains(&"account"));
    let long = "1".repeat(101);
    let answers = json!({ "account": long, "opening_balance": "80.00", "read_again": "true" });

    let again = pass_on(&assistant, &asked, answers).await;

    assert_eq!(ollama.questions_asked(), 2);
    assert!(!again.to_string().contains(&long));
    assert!(again.to_string().contains("80.00"));
}

#[tokio::test]
async fn an_answer_longer_than_anything_asked_for_is_refused_and_not_repeated() {
    let files = with_january(&without_facts(0));
    let ollama = FakeOllama::start(Mood::Right);
    let assistant = assistant_for(&files, &ollama).await;
    let mut asked = assistant.ask("export_statements", json!({})).await;
    for (length, is_too_long) in [(100, false), (101, true)] {
        let answers = with(&january(), json!({ "account": "1".repeat(length) }));

        asked = pass_on(&assistant, &asked, answers).await;

        let question = &asked["questions"][0];
        let about = question["about"].as_str().unwrap();
        assert_eq!(about.contains("An answer is too long."), is_too_long);
        let suggested = |place: usize| question["ask_for"][place]["suggested"].as_str().unwrap();
        assert_eq!(suggested(0).is_empty(), is_too_long);
        assert_eq!(suggested(1), "2020-01-01");
    }
}
