use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rmcp::model::ElicitResult;
use serde_json::{Value, json};
use statementproof_made_up_statements::draw_pages;

use crate::assistant::{Assistant, Owner, accept, cancel, decline, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::mood::Mood;
use crate::shown_forms::{exported, january, message, names, without_facts, without_outbox};

const USUAL: &str = "~/StatementProof/exports";

fn with_january() -> BankFiles {
    let files = BankFiles::new();
    files.add_month(0);
    files
}

fn real_path(files: &BankFiles, folder: &str) -> PathBuf {
    fs::canonicalize(files.folder("")).unwrap().join(folder)
}

fn name(folder: &Path) -> Value {
    json!({ "folder": folder })
}

fn agreed(folder: &Path) -> Value {
    json!({ "folder": folder, "user_agreed": true })
}

fn mode(folder: &Path) -> u32 {
    fs::metadata(folder).unwrap().permissions().mode() & 0o777
}

async fn assert_no_folder(assistant: &Assistant) {
    assert_eq!(
        assistant.refusal("export_statements", json!({})).await,
        json!({ "error": "export_folder_required" })
    );
}

#[tokio::test]
async fn the_first_export_asks_where_to_save_and_later_ones_do_not() {
    for way in ways_to_ask() {
        let files = with_january();
        let folder = files.folder("budget/2026");
        let typed = json!({ "folder": folder });
        let owner = Owner::answering(move |_, _| accept(typed.clone()));
        let settings = without_outbox(&files, "");
        let assistant = Assistant::connect_for(owner, &settings, way.clone()).await;
        let unread = assistant.ask("export_statements", json!({})).await;
        assert_eq!(unread["pages_to_read"], 1);
        assistant.read_pages(Mood::Careful).await;
        assert_no_folder(&assistant).await;

        let answer = assistant.ask("ask_where_to_save", json!({})).await;

        assert_eq!(answer, json!({ "permission": "given" }));
        let forms = assistant.forms();
        assert_eq!(names(&forms[0]), ["folder"]);
        assert!(message(&forms[0]).contains(USUAL), "{}", forms[0]);
        let schema = &forms[0]["requestedSchema"];
        assert_eq!(schema["properties"]["folder"]["default"], USUAL);
        assert_eq!(schema.get("required"), None);
        assert_eq!([mode(&folder), mode(folder.parent().unwrap())], [0o700; 2]);
        let result = assistant.ask("export_statements", json!({})).await;
        assert_eq!(result["exports"], exported(2));
        assert_eq!(file_names(&folder).len(), 1);
        assert_eq!(file_names(&files.folder("outbox")), [""; 0]);

        let later = Assistant::connect_for(Owner::without_forms(), &settings, way).await;
        let again = json!({ "formats": ["csv"] });
        let result = later.ask("export_statements", again).await;
        assert_eq!(result["exports"].as_array().unwrap().len(), 1);
        assert_eq!(file_names(&folder).len(), 2);
        assert_eq!(assistant.forms().len(), 1);
    }
}

#[tokio::test]
async fn a_folder_the_user_names_needs_one_click_and_stays_the_one() {
    for way in ways_to_ask() {
        let files = with_january();
        let settings = without_outbox(&files, "");
        let owner = Owner::answering(|_, _| accept(json!({})));
        let assistant = Assistant::connect_for(owner, &settings, way).await;
        let (new, old) = (files.folder("new"), files.folder("outbox"));

        for folder in [&new, &new, &old, &old] {
            let answer = assistant.ask("ask_where_to_save", name(folder)).await;
            assert_eq!(answer, json!({ "permission": "given" }));
        }

        let forms = assistant.forms();
        assert_eq!(forms.len(), 2);
        for (form, folder, consequence) in [
            (&forms[0], "new", "The folder does not exist yet."),
            (&forms[1], "outbox", "already in it stay as they are."),
        ] {
            assert_eq!(names(form), Vec::<&str>::new());
            let shown = format!("\n\n\"{}\"\n\n", real_path(&files, folder).display());
            assert!(message(form).contains(&shown), "{form}");
            assert!(message(form).contains(consequence), "{form}");
        }
        let result = assistant.export(json!({})).await;
        assert_eq!(result["exports"], exported(2));
        assert_eq!([&old, &new].map(|folder| file_names(folder).len()), [1, 0]);
    }
}

#[tokio::test]
async fn an_assistant_that_shows_forms_cannot_choose_the_folder_itself() {
    for way in ways_to_ask() {
        for refuse in [decline as fn() -> ElicitResult, cancel] {
            let files = with_january();
            let owner = Owner::answering(move |_, _| refuse());
            let settings = without_outbox(&files, "");
            let assistant = Assistant::connect_for(owner, &settings, way.clone()).await;
            let folder = files.folder("budget");
            assistant.read_pages(Mood::Careful).await;

            for request in [agreed(&folder), json!({ "user_agreed": true })] {
                assert_eq!(
                    assistant.ask("ask_where_to_save", request).await,
                    json!({ "permission": "refused" })
                );
            }

            assert_eq!(assistant.forms().len(), 2);
            assert!(!folder.exists());
            assert_no_folder(&assistant).await;
        }
    }
}

#[tokio::test]
async fn without_a_form_the_user_says_the_folder_in_the_conversation() {
    let [way, _] = ways_to_ask();
    for owner in [Owner::without_forms(), Owner::with_broken_forms()] {
        let files = with_january();
        let settings = without_outbox(&files, "");
        let assistant = Assistant::connect_for(owner, &settings, way.clone()).await;
        let (first, second) = (files.folder("first"), files.folder("second"));

        let unasked = assistant.ask("ask_where_to_save", agreed(&first)).await;
        let given = assistant.ask("ask_where_to_save", agreed(&first)).await;
        let open = assistant.ask("ask_where_to_save", json!({})).await;
        let named = assistant.ask("ask_where_to_save", agreed(&second)).await;
        let asked_anew = assistant.ask("ask_where_to_save", agreed(&first)).await;

        assert_eq!(unasked["permission"], "ask_the_user");
        let question = unasked["question"].as_str().unwrap();
        let shown = real_path(&files, "first");
        assert!(question.contains(shown.to_str().unwrap()), "{question}");
        assert_eq!(given["permission"], "given");
        assert_eq!(open["permission"], "ask_the_user");
        let question = open["question"].as_str().unwrap();
        assert!(question.contains(shown.to_str().unwrap()), "{question}");
        assert_eq!(named["permission"], "given");
        assert_eq!(asked_anew["permission"], "ask_the_user");
        let result = assistant.export(json!({})).await;
        assert_eq!(result["exports"], exported(2));
        assert_eq!(file_names(&second).len(), 1);
    }
}

#[tokio::test]
async fn a_permission_to_read_a_folder_is_none_to_save_there() {
    let files = with_january();
    let assistant = Assistant::connect(&without_outbox(&files, "")).await;
    let folder = files.folder("outbox");

    let to_read = assistant.ask("ask_for_folder", name(&folder)).await;
    let to_save = assistant.ask("ask_where_to_save", agreed(&folder)).await;
    let read = assistant.ask("ask_for_folder", agreed(&folder)).await;
    let saved = assistant.ask("ask_where_to_save", agreed(&folder)).await;

    let answers = [to_read, to_save, read, saved].map(|answer| answer["permission"].clone());
    assert_eq!(answers, ["ask_the_user", "ask_the_user", "given", "given"]);
}

#[tokio::test]
async fn a_folder_that_cannot_hold_the_exports_gets_a_clear_answer() {
    let files = with_january();
    let locked = files.folder("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, Permissions::from_mode(0o500)).unwrap();
    let file = files.folder("statements/synthetic-card-1234-0.pdf");
    let cases = [
        (PathBuf::from("budget"), "full_path_required"),
        (files.folder("state"), "folder_in_the_way"),
        (files.folder("state/new"), "folder_in_the_way"),
        (files.folder(""), "folder_in_the_way"),
        (file, "folder_not_writable"),
        (locked.clone(), "folder_not_writable"),
        (locked.join("new"), "folder_not_writable"),
    ];
    let typed = cases.clone().map(|(folder, _)| folder);
    let owner = Owner::answering(move |shown, _| accept(json!({ "folder": typed[shown] })));
    let [way, _] = ways_to_ask();
    let assistant = Assistant::connect_for(owner, &without_outbox(&files, ""), way).await;
    assistant.read_pages(Mood::Careful).await;

    for (folder, problem) in &cases {
        assert_eq!(
            assistant.refusal("ask_where_to_save", json!({})).await,
            json!({ "error": problem }),
            "{folder:?}"
        );
    }
    for (folder, problem) in &cases[..5] {
        assert_eq!(
            assistant.refusal("ask_where_to_save", name(folder)).await,
            json!({ "error": problem }),
            "{folder:?}"
        );
    }

    fs::set_permissions(&locked, Permissions::from_mode(0o700)).unwrap();
    assert_no_folder(&assistant).await;
    assert_eq!(assistant.forms().len(), cases.len());
}

#[tokio::test]
async fn a_folder_that_something_else_replaced_is_asked_for_again() {
    let files = with_january();
    let folder = files.folder("budget");
    let shown = real_path(&files, "budget");
    let owner = Owner::answering(|_, _| accept(json!({})));
    let [way, _] = ways_to_ask();
    let assistant = Assistant::connect_for(owner, &without_outbox(&files, ""), way).await;
    assistant.ask("ask_where_to_save", name(&folder)).await;
    fs::remove_dir(&folder).unwrap();
    fs::write(&folder, "").unwrap();
    assistant.read_pages(Mood::Careful).await;

    assert_no_folder(&assistant).await;
    fs::remove_file(&folder).unwrap();
    let answer = assistant.ask("ask_where_to_save", json!({})).await;

    assert_eq!(answer["permission"], "given");
    let suggested = &assistant.forms()[1]["requestedSchema"]["properties"]["folder"]["default"];
    assert_eq!(*suggested, json!(shown));
    let result = assistant.ask("export_statements", json!({})).await;
    assert_eq!(result["exports"], exported(2));
    assert_eq!(file_names(&folder).len(), 1);
}

#[tokio::test]
async fn exports_can_go_into_the_folder_of_the_statements() {
    for inside in ["statements", "statements/exports"] {
        let files = with_january();
        let owner = Owner::answering(|_, _| accept(json!({})));
        let [way, _] = ways_to_ask();
        let assistant = Assistant::connect_for(owner, &without_outbox(&files, ""), way).await;
        let folder = files.folder(inside);
        assistant.ask("ask_where_to_save", name(&folder)).await;

        let result = assistant.export(json!({})).await;
        let listed = assistant.ask("list_statements", json!({})).await;

        assert_eq!(result["exports"], exported(2));
        assert!(
            file_names(&folder)
                .iter()
                .any(|name| name.ends_with(".ofx"))
        );
        assert_eq!(listed["files"]["pdf"], 1);
        assert_eq!(listed["files"]["not_pdf"], 0);
    }
}

#[tokio::test]
async fn the_folder_is_asked_for_before_other_questions_and_never_for_nothing() {
    let files = BankFiles::new();
    let settings = without_outbox(&files, "");
    let folder = files.folder("budget");
    let owner = Owner::answering(|_, form| {
        accept(match names(form)[..] {
            [] => json!({}),
            _ => january(),
        })
    });
    let [way, _] = ways_to_ask();
    let assistant = Assistant::connect_for(owner, &settings, way).await;

    let nothing = assistant.export(json!({})).await;
    files.write("scan.pdf", draw_pages(&[""]));
    let unreadable = assistant.export(json!({})).await;
    let notices = assistant.forms().len();
    files.write("january.pdf", draw_pages(&[without_facts(0)]));
    assistant.read_pages(Mood::Careful).await;
    assert_no_folder(&assistant).await;
    assert_eq!(assistant.forms().len(), notices);
    assistant.ask("ask_where_to_save", name(&folder)).await;
    let result = assistant.ask("export_statements", json!({})).await;

    assert_eq!(nothing["exports"], json!([]));
    assert_eq!(unreadable["exports"], json!([]));
    assert_eq!(result["exports"], exported(2));
    assert_eq!(file_names(&folder).len(), 1);
}

#[tokio::test]
async fn a_configured_outbox_is_never_asked_for_or_changed() {
    let files = with_january();
    let configured = Assistant::connect(&files.settings("")).await;
    let open = Assistant::connect(&without_outbox(&files, "")).await;

    for (assistant, is_open) in [(&configured, false), (&open, true)] {
        let tools = assistant.tools().await;
        let has_the_tool = tools.iter().any(|tool| tool.name == "ask_where_to_save");
        assert_eq!(has_the_tool, is_open);
        let introduction = assistant.introduction()["instructions"].to_string();
        assert_eq!(introduction.contains("ask_where_to_save"), is_open);
        assert_eq!(introduction.contains("configuration file says"), !is_open);
    }
    let result = configured.export(json!({})).await;
    assert_eq!(result["exports"], exported(2));
    assert_eq!(file_names(&files.folder("outbox")).len(), 1);
}
