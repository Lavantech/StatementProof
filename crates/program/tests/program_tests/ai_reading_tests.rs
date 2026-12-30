use serde_json::json;

use crate::assistant::{ask, connect, process};
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::program::{Configured, start_problem};

fn with_one_statement(settings: &str) -> Configured {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    Configured::with(files, settings)
}

#[tokio::test]
async fn an_assistant_has_a_pdf_read_and_sees_only_codes() {
    let ollama = FakeOllama::start(Mood::Busy);
    for (mood, causes) in [
        (Mood::Busy, json!(["ai_unavailable"])),
        (Mood::Invents, json!(["ai_answer_unusable"])),
        (
            Mood::LeavesOneOut,
            json!(["balance_change_differs", "pdf_entry_not_read_by_ai"]),
        ),
    ] {
        ollama.set(mood);
        let configured = with_one_statement(&ollama.settings());
        let assistant = connect(&configured.path).await;

        assert_eq!(process(&assistant).await["needs_review"], 1);
        let review = ask(&assistant, "list_review_items").await;

        let mut found: Vec<String> =
            serde_json::from_value(review["items"][0]["causes"].clone()).unwrap();
        found.sort();
        assert_eq!(json!(found), causes);
        assert!(!review.to_string().contains("SYNTHETIC"));
        assistant.cancel().await.unwrap();
    }
}

#[tokio::test]
async fn a_statement_is_read_once_recorded_and_exported() {
    let ollama = FakeOllama::start(Mood::Right);
    let configured = with_one_statement(&ollama.settings());
    let assistant = connect(&configured.path).await;

    assert_eq!(process(&assistant).await["recorded"], 1);
    let exported = ask(&assistant, "export_statements").await;

    assert_eq!(exported["exports"].as_array().unwrap().len(), 1);
    assert_eq!(ollama.questions_asked(), 1);
}

#[test]
fn a_cloud_model_without_a_readable_key_stops_the_start() {
    let configured = with_one_statement(
        "ai = \"cloud\"\n[ai.cloud]\nprovider = \"anthropic\"\nmodel = \"synthetic\"\n\
        key_file = \"/missing/key\"\n",
    );

    assert_eq!(
        start_problem("mcp", &configured.path),
        "statementproof: cannot read a key from the file /missing/key named under [ai.cloud]\n"
    );
}
