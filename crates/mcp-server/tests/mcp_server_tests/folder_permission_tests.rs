use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rmcp::model::ElicitResult;
use serde_json::{Value, json};
use statementproof_local_processor::{Configuration, LocalProcessor};

use crate::assistant::{Assistant, Owner, accept, cancel, decline, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::mood::Mood;
use crate::shown_forms::{exported, message, names};
use crate::without_statements::without_statements;
use crate::written_reading::written_reading;

const PLACE_TOOLS: [&str; 2] = ["read_pages", "export_statements"];

fn with_january_elsewhere() -> (BankFiles, PathBuf) {
    let folder = format!("elsewhere-{}", "long-name-".repeat(15));
    let files = BankFiles::new(&["home", &folder]);
    files.add_month(&folder, 0);
    let real_path = fs::canonicalize(files.folder(&folder, "")).unwrap();
    (files, real_path)
}

fn name(folder: &Path) -> Value {
    json!({ "folder": folder })
}

fn agreed(folder: &Path) -> Value {
    json!({ "folder": folder, "user_agreed": true })
}

async fn assert_not_permitted(assistant: &Assistant, folder: &Path) {
    for tool in PLACE_TOOLS {
        assert_eq!(
            assistant.refusal(tool, name(folder)).await,
            json!({ "error": "folder_not_permitted" })
        );
    }
}

#[tokio::test]
async fn a_named_folder_is_processed_as_soon_as_the_user_permits_it() {
    for way in ways_to_ask() {
        let (files, folder) = with_january_elsewhere();
        let settings = without_statements(&files, "home");
        let owner = Owner::answering(|_, _| accept(json!({})));
        let assistant = Assistant::connect_for(owner, &settings, way).await;
        assert_not_permitted(&assistant, &folder).await;

        let first = assistant.ask("ask_for_folder", name(&folder)).await;
        let second = assistant.ask("ask_for_folder", name(&folder)).await;

        let given = json!({ "workspace": "home", "permission": "given" });
        assert_eq!([&first, &second], [&given, &given]);
        let forms = assistant.forms();
        assert_eq!(forms.len(), 1);
        assert_eq!(names(&forms[0]), Vec::<&str>::new());
        let shown = format!("\n\n\"{}\"\n\n", folder.display());
        assert!(message(&forms[0]).contains(&shown), "{}", forms[0]);
        let pages = assistant.ask("read_pages", name(&folder)).await;
        let mut reading = written_reading(&pages["pages"], |lines| Mood::Careful.read(lines));
        reading["folder"] = json!(folder);
        assert_eq!(assistant.ask("read_pages", reading).await["accepted"], 1);
        let result = assistant.ask("export_statements", name(&folder)).await;
        assert_eq!(result["exports"], exported(2));
    }
}

#[tokio::test]
async fn an_assistant_that_shows_forms_cannot_permit_a_folder_itself() {
    for way in ways_to_ask() {
        for refuse in [decline as fn() -> ElicitResult, cancel] {
            let (files, folder) = with_january_elsewhere();
            let settings = without_statements(&files, "home");
            let owner = Owner::answering(move |_, _| refuse());
            let assistant = Assistant::connect_for(owner, &settings, way.clone()).await;

            for tries in 1..=2 {
                assert_eq!(
                    assistant.ask("ask_for_folder", agreed(&folder)).await,
                    json!({ "workspace": "home", "permission": "refused" })
                );
                assert_eq!(assistant.forms().len(), tries);
            }

            assert_not_permitted(&assistant, &folder).await;
        }
    }
}

#[tokio::test]
async fn without_a_form_the_user_is_asked_in_the_conversation_first() {
    let [way, _] = ways_to_ask();
    for owner in [Owner::without_forms(), Owner::with_broken_forms()] {
        let (files, folder) = with_january_elsewhere();
        let settings = without_statements(&files, "home");
        let assistant = Assistant::connect_for(owner, &settings, way.clone()).await;

        let unasked = assistant.ask("ask_for_folder", agreed(&folder)).await;
        let again = assistant.ask("ask_for_folder", name(&folder)).await;
        assert_not_permitted(&assistant, &folder).await;
        let given = assistant.ask("ask_for_folder", agreed(&folder)).await;

        assert_eq!(unasked["permission"], "ask_the_user");
        let question = unasked["question"].as_str().unwrap();
        assert!(question.contains(folder.to_str().unwrap()), "{question}");
        assert_eq!(again, unasked);
        assert_eq!(given["permission"], "given");
        let unread = assistant.ask("export_statements", name(&folder)).await;
        assert_eq!(unread["pages_to_read"], 1);

        let processor = LocalProcessor::open(&Configuration::parse(&settings).unwrap()).unwrap();
        let workspace = &processor.workspaces()["home"];
        assert_eq!(workspace.take_back_permission(&folder), Ok(true));
        assert_not_permitted(&assistant, &folder).await;
        let asked_anew = assistant.ask("ask_for_folder", agreed(&folder)).await;
        assert_eq!(asked_anew["permission"], "ask_the_user");
    }
}

#[tokio::test]
async fn a_folder_that_cannot_be_used_gets_a_clear_answer() {
    let (files, folder) = with_january_elsewhere();
    let settings = without_statements(&files, "home");
    let assistant = Assistant::connect(&settings).await;
    for tool in PLACE_TOOLS {
        assert_eq!(
            assistant.refusal(tool, json!({})).await,
            json!({ "error": "folder_required" })
        );
    }
    let listed = assistant.ask("list_statements", json!({})).await;
    assert_eq!(listed["workspaces"][0]["files"]["pdf"], 0);
    let private = folder.join("private");
    fs::create_dir(&private).unwrap();
    fs::set_permissions(&private, Permissions::from_mode(0o000)).unwrap();

    for (named, problem) in [
        (Path::new("statements"), "full_path_required"),
        (&folder.join("missing"), "folder_not_found"),
        (&private, "folder_not_readable"),
        (&files.folder("home", "outbox"), "folder_in_the_way"),
        (&files.folder("home", ""), "folder_in_the_way"),
    ] {
        assert_eq!(
            assistant.refusal("ask_for_folder", name(named)).await,
            json!({ "error": problem })
        );
    }

    fs::set_permissions(&private, Permissions::from_mode(0o700)).unwrap();
}

#[tokio::test]
async fn an_answer_goes_on_with_the_folder_of_the_question() {
    let (files, folder) = with_january_elsewhere();
    let settings = without_statements(&files, "home") + "[assistant]\nmay_pass_answers = true";
    let assistant = Assistant::connect(&settings).await;

    let answers = json!({ "question_id": "none", "answers": {}, "folder": folder });
    let refused = assistant.refusal("answer_questions", answers).await;

    assert_eq!(refused, json!({ "error": "folder_not_permitted" }));
}
