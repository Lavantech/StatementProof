use serde_json::{Value, json};

use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::file_names::file_names;
use crate::shown_forms::{january, with_january, without_facts};

fn with_one_month() -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files
}

fn formats_in(result: &Value) -> Vec<&str> {
    let exports = result["exports"].as_array().unwrap();
    let is_complete = |export: &&Value| export["transactions"] == 2 && export["problem"].is_null();
    assert!(
        exports.iter().all(|export| is_complete(&export)),
        "{exports:?}"
    );
    exports
        .iter()
        .map(|export| export["format"].as_str().unwrap())
        .collect()
}

fn endings(files: &BankFiles) -> Vec<String> {
    let names = file_names(&files.folder("home", "outbox")).into_iter();
    let mut endings: Vec<String> = names
        .map(|name| name.rsplit_once('.').unwrap().1.to_owned())
        .collect();
    endings.sort();
    endings
}

#[tokio::test]
async fn the_user_can_ask_for_any_format_and_each_one_remembers_its_own_exports() {
    let files = with_one_month();
    let ollama = FakeOllama::start(Mood::Right);
    let assistant = Assistant::connect(&files.settings("home", &ollama.settings())).await;
    let export = async |formats: Value| {
        let result = assistant.ask("export_statements", json!({ "formats": formats }));
        formats_in(&result.await).join(" ")
    };

    assert_eq!(export(json!(["xlsx", "csv", "csv"])).await, "csv xlsx");
    assert_eq!(export(json!(["csv"])).await, "");
    assert_eq!(export(json!([])).await, "ofx");
    assert_eq!(export(json!(["ofx", "csv", "xlsx"])).await, "");
    assert_eq!(endings(&files), ["csv", "ofx", "xlsx"]);
}

#[tokio::test]
async fn the_configuration_chooses_the_formats_nobody_asked_for() {
    let files = with_one_month();
    let ollama = FakeOllama::start(Mood::Right);
    let settings = format!(
        "export_formats = [\"xlsx\", \"ofx\"]\n{}",
        ollama.settings()
    );
    let assistant = Assistant::connect(&files.settings("home", &settings)).await;

    let result = assistant.ask("export_statements", json!({})).await;

    assert_eq!(formats_in(&result), ["ofx", "xlsx"]);
    assert_eq!(endings(&files), ["ofx", "xlsx"]);
}

#[tokio::test]
async fn an_answer_in_words_continues_with_the_same_format() {
    let files = with_january(&without_facts(0));
    let ollama = FakeOllama::start(Mood::Right);
    let settings = format!("{}[assistant]\nmay_pass_answers = true", ollama.settings());
    let assistant = Assistant::connect(&files.settings("home", &settings)).await;
    let formats = json!(["csv"]);
    let request = json!({ "formats": formats });
    let asked = assistant.ask("export_statements", request).await;

    let id = &asked["questions"][0]["question_id"];
    let request = json!({ "question_id": id, "answers": january(), "formats": formats });
    let result = assistant.ask("answer_questions", request).await;

    assert_eq!(formats_in(&result), ["csv"]);
    assert_eq!(endings(&files), ["csv"]);
}
