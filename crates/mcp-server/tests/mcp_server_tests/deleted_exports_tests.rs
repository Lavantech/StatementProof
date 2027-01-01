use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::{Value, json};
use statementproof_local_workspace::shorten_home;

use crate::assistant::{Assistant, Owner, accept, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::shown_forms::without_outbox;
use crate::synthetic_statement::pdf_of;

const AGAIN: &str = "replaces_missing_file";

async fn saving_in(files: &BankFiles, folder: &Path) -> Assistant {
    let owner = Owner::answering(|_, _| accept(json!({})));
    let [way, _] = ways_to_ask();
    let assistant = Assistant::connect_for(owner, &without_outbox(files, ""), way).await;
    let named = json!({ "folder": folder });
    let answer = assistant.ask("ask_where_to_save", named).await;
    assert_eq!(answer["permission"], "given");
    assistant
}

fn january_and_march() -> BankFiles {
    let files = BankFiles::new();
    files.add_month(0);
    files.add_month(2);
    files
}

fn shown(folder: &Path) -> Value {
    json!(shorten_home(&fs::canonicalize(folder).unwrap()))
}

fn already_exported(folder: &Path) -> Value {
    json!([{
        "format": "ofx",
        "folder": shown(folder),
        "statements": 2,
        "first_day": "2020-01-01",
        "last_day": "2020-03-28",
    }])
}

fn written(result: &Value) -> Vec<(&Value, &Value)> {
    let exports = result["exports"].as_array().unwrap().iter();
    exports
        .map(|export| (&export["first_day"], &export[AGAIN]))
        .collect()
}

#[tokio::test]
async fn deleted_files_are_written_again_without_a_question() {
    type Delete = fn(&Path);
    let ways: [(Delete, usize); 2] = [
        (|folder| fs::remove_dir_all(folder).unwrap(), 2),
        (
            |folder| fs::remove_file(folder.join(&file_names(folder)[0])).unwrap(),
            1,
        ),
    ];
    for (delete, missing) in ways {
        let files = january_and_march();
        let folder = files.folder("budget");
        let assistant = saving_in(&files, &folder).await;
        let first = assistant.export(json!({})).await;
        let (before, forms) = (file_names(&folder), assistant.forms().len());
        delete(&folder);

        let second = assistant.ask("export_statements", json!({})).await;
        let third = assistant.ask("export_statements", json!({})).await;

        assert_eq!(first["saved_in"], shown(&folder));
        assert!(written(&first).iter().all(|(_, again)| **again == false));
        assert_eq!(second["saved_in"], shown(&folder));
        assert_eq!(written(&second).len(), missing);
        assert!(written(&second).iter().all(|(_, again)| **again == true));
        assert_eq!(written(&third), []);
        assert_eq!(third["already_exported"], already_exported(&folder));
        assert_eq!(file_names(&folder), before);
        assert_eq!(assistant.forms().len(), forms);
    }
}

#[tokio::test]
async fn files_that_still_exist_are_found_in_the_folder_they_were_saved_in() {
    let files = january_and_march();
    let (old, new) = (files.folder("old"), files.folder("new"));
    let assistant = saving_in(&files, &old).await;
    let first = assistant.export(json!({})).await;
    assert_eq!(first["already_exported"], json!([]));
    let named = json!({ "folder": new });
    assistant.ask("ask_where_to_save", named).await;

    let again = assistant.ask("export_statements", json!({})).await;

    assert_eq!(written(&again), []);
    assert_eq!(again["saved_in"], Value::Null);
    assert_eq!(again["already_exported"], already_exported(&old));
    assert_eq!(file_names(&new), [""; 0]);

    fs::remove_dir_all(&old).unwrap();
    let moved = assistant.ask("export_statements", json!({})).await;

    assert_eq!(written(&moved).len(), 2);
    assert_eq!(moved["saved_in"], shown(&new));
    assert_eq!(moved["already_exported"], json!([]));
    assert_eq!(file_names(&new).len(), 2);
    assert!(!old.exists());
}

#[tokio::test]
async fn a_folder_that_cannot_be_looked_into_keeps_its_files() {
    let files = january_and_march();
    let (old, new) = (files.folder("old"), files.folder("new"));
    let assistant = saving_in(&files, &old).await;
    assistant.export(json!({})).await;
    let named = json!({ "folder": new });
    assistant.ask("ask_where_to_save", named).await;
    let expected = already_exported(&old);
    fs::set_permissions(&old, Permissions::from_mode(0o000)).unwrap();

    let again = assistant.ask("export_statements", json!({})).await;

    fs::set_permissions(&old, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(again["already_exported"], expected);
    assert_eq!(file_names(&new), [""; 0]);
}

#[tokio::test]
async fn only_statements_in_the_named_folder_are_written_again() {
    let files = BankFiles::new();
    for (folder, month) in [("january", 0), ("march", 2)] {
        let folder = files.folder("statements").join(folder);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("statement.pdf"), pdf_of(month)).unwrap();
    }
    let folder = files.folder("budget");
    let assistant = saving_in(&files, &folder).await;
    assistant.export(json!({})).await;
    fs::remove_dir_all(&folder).unwrap();

    let march = json!({ "folder": files.folder("statements/march") });
    let result = assistant.ask("export_statements", march).await;

    assert_eq!(written(&result), [(&json!("2020-03-01"), &json!(true))]);
    assert_eq!(result["already_exported"], json!([]));
    assert_eq!(file_names(&folder).len(), 1);
}

#[tokio::test]
async fn a_deleted_file_counts_as_not_exported_in_the_list() {
    let files = january_and_march();
    let folder = files.folder("budget");
    let assistant = saving_in(&files, &folder).await;
    assistant.export(json!({})).await;
    let not_exported = async || {
        let listed = assistant.ask("list_statements", json!({})).await;
        [0, 1].map(|statement| listed["recorded_statements"][statement]["not_exported"].clone())
    };
    assert_eq!(not_exported().await, [0, 0]);

    fs::remove_file(folder.join(&file_names(&folder)[0])).unwrap();
    assert_eq!(not_exported().await, [2, 0]);

    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(not_exported().await, [2, 2]);
    assert!(!folder.exists());
}
