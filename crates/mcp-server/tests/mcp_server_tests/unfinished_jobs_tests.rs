use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use serde_json::json;
use statementproof_local_processor::{Configuration, JobState, LocalProcessor};

use crate::assistant::{Assistant, accept, decline, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::fake_server::{FakeServer, Reply};
use crate::file_names::file_names;
use crate::full_disk::{accept_results, refuse_results};
use crate::shown_forms::{export, export_with, january, with_csv};
use crate::synthetic_statement::{csv_of, pdf_of};

const MOMENT: Duration = Duration::from_millis(5);
const IN_WORDS: &str = "[assistant]\nmay_pass_answers = true";

fn stop_another_program_halfway(files: &BankFiles, ollama: &FakeOllama) {
    let settings = files.settings("home", &ollama.settings());
    let other = LocalProcessor::open(&Configuration::parse(&settings).unwrap()).unwrap();
    let workspace = &other.workspaces()["home"];
    let status = || workspace.job(None).unwrap().unwrap();
    let unanswered = ollama.hold_answers();
    workspace.process().unwrap();
    while status().job.items[0].outcome.is_none() {
        thread::sleep(MOMENT);
    }
    refuse_results(files, "home");
    drop(unanswered);
    while status().state == JobState::Running {
        thread::sleep(MOMENT);
    }
    accept_results(files, "home");
    assert_eq!(status().state, JobState::Interrupted);
}

#[tokio::test]
async fn an_answer_is_exported_although_another_program_left_a_job_unfinished() {
    for way in ways_to_ask() {
        let ollama = Arc::new(FakeOllama::start(Mood::Right));
        let model = Arc::clone(&ollama);
        let files = Arc::new(with_csv(&csv_of(0)));
        let folders = Arc::clone(&files);

        let (result, forms) = export(&files, &ollama.settings(), way, move |_, _| {
            folders.write("home", "later.pdf", pdf_of(1));
            stop_another_program_halfway(&folders, &model);
            accept(january())
        })
        .await;

        assert_eq!(forms.len(), 1);
        assert_eq!(result["state"], "finished");
        assert_eq!(result["waiting"], json!([]));
        assert_eq!(result["exports"].as_array().unwrap().len(), 2, "{result}");
    }
}

#[tokio::test]
async fn a_statement_that_keeps_arriving_too_late_is_named() {
    let files = Arc::new(BankFiles::new(&["home"]));
    files.write("home", "january.pdf", pdf_of(0));
    let folders = Arc::clone(&files);
    let months = AtomicUsize::new(0);
    let never_usable = json!({
        "message": { "role": "assistant", "content": "{}" },
        "done_reason": "stop",
    });
    let model = FakeServer::start(move |request| {
        if request.path == "/api/chat" {
            folders.add_month("home", months.fetch_add(1, Ordering::SeqCst) + 1);
        }
        Reply::ok(&never_usable)
    });
    let settings = format!(
        "ai = \"local\"\n[ai.local]\naddress = {:?}\nmodel = \"synthetic\"\n",
        model.address()
    );

    let (result, _) = export_with(&files, &settings, |_, _| decline()).await;

    let waiting = result["waiting"].as_array().unwrap();
    let too_late: Vec<_> = waiting
        .iter()
        .filter(|statement| statement["causes"] == json!(["sources_changed"]))
        .collect();
    let months = file_pairs(&files);
    let exported = result["exports"].as_array().unwrap().len();
    assert_eq!(result["state"], "finished");
    assert!(!too_late.is_empty(), "{result}");
    assert_eq!(too_late[0]["question"], "none");
    assert_eq!(exported + too_late.len(), months);
}

#[tokio::test]
async fn an_answered_statement_is_named_when_the_job_stops() {
    let files = Arc::new(with_csv(&csv_of(0)));
    let folders = Arc::clone(&files);

    let (result, _) = export_with(&files, "", move |_, _| {
        folders.write("home", "added.csv", csv_of(1));
        folders.write("home", "added.pdf", pdf_of(1));
        refuse_results(&folders, "home");
        accept(january())
    })
    .await;

    let waiting = result["waiting"].as_array().unwrap();
    assert_eq!(result["state"], "interrupted");
    assert_eq!(result["exports"], json!([]));
    assert_eq!(waiting.len(), 2, "{result}");
    for statement in waiting {
        assert_eq!(statement["causes"], json!(["sources_changed"]));
    }
}

fn file_pairs(files: &BankFiles) -> usize {
    let names = file_names(&files.folder("home", "statements"));
    names.iter().filter(|name| name.ends_with(".csv")).count()
}

#[tokio::test]
async fn another_reading_waits_for_a_job_that_runs() {
    let ollama = FakeOllama::start(Mood::LeavesOneOut);
    let files = BankFiles::new(&["home"]);
    files.write("home", "january.pdf", pdf_of(0));
    let settings = format!("{}{IN_WORDS}", ollama.settings());
    let assistant = Assistant::connect_impatiently(&files.settings("home", &settings)).await;
    assistant.ask("process_statements", json!({})).await;
    assistant.finish_job().await;
    let asked = assistant.ask("export_statements", json!({})).await;
    let read_again = json!({
        "question_id": asked["questions"][0]["question_id"],
        "answers": { "read_again": "true" },
    });
    files.write("home", "later.pdf", pdf_of(1));
    let unanswered = ollama.hold_answers();
    assistant.ask("process_statements", json!({})).await;

    let busy = assistant.ask("answer_questions", read_again.clone()).await;
    drop(unanswered);
    assistant.finish_job().await;
    let started = assistant.ask("answer_questions", read_again).await;
    assistant.finish_job().await;

    let about = busy["questions"][0]["about"].as_str().unwrap();
    assert!(about.contains("still working on your statements"), "{busy}");
    assert_eq!(started["state"], "running");
    assert_eq!(ollama.questions_asked(), 3);
}
