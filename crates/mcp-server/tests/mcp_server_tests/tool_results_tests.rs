use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::full_disk::{accept_results, refuse_results};
use crate::mood::Mood;
use crate::synthetic_statement::{pdf_of, text_of};
use serde_json::{Value, json};
use statementproof_made_up_statements::draw_pages;

fn with_a_wrong_balance(month: usize) -> Vec<u8> {
    draw_pages(&[text_of(month).replace("$615.50", "$616.50")])
}

fn one_of_each() -> BankFiles {
    let files = BankFiles::new();
    files.add_month(0);
    files.write("copy.pdf", pdf_of(0));
    files.write("damaged.pdf", "%PDF-1.7 damaged");
    files.write("differs.pdf", with_a_wrong_balance(1));
    files.write("notes.txt", "SYNTHETIC NOTES");
    files.write("january.csv", "SYNTHETIC CSV");
    files
}

async fn assistant(files: &BankFiles) -> Assistant {
    Assistant::connect(&files.settings("")).await
}

fn january(problem: Option<&str>) -> Value {
    json!([{
        "first_day": "2020-01-01",
        "last_day": "2020-01-28",
        "format": "ofx",
        "transactions": if problem.is_none() { 2 } else { 0 },
        "replaces_missing_file": false,
        "problem": problem
    }])
}

#[tokio::test]
async fn results_that_cannot_be_saved_are_reported() {
    let files = BankFiles::new();
    files.add_month(0);
    let assistant = assistant(&files).await;
    assistant.read_pages(Mood::Careful).await;
    refuse_results(&files);

    assert_eq!(
        assistant.refusal("export_statements", json!({})).await,
        json!({"error": "state_unavailable"})
    );
    accept_results(&files);
    let result = assistant.ask("export_statements", json!({})).await;
    assert_eq!(result["exports"], january(None));
}

#[tokio::test]
async fn the_files_are_counted_by_what_can_be_done_with_them() {
    let files = one_of_each();
    symlink("/etc/hosts", files.folder("statements").join("link.pdf")).unwrap();

    assert_eq!(
        assistant(&files)
            .await
            .ask("list_statements", json!({}))
            .await,
        json!({
            "files": {
                "pdf": 3,
                "exact_copies": 1,
                "not_opened": 1,
                "not_pdf": 2
            },
            "recorded_statements": [],
            "statement_gaps": []
        })
    );
}

#[tokio::test]
async fn every_statement_is_exported_or_waits_with_its_reasons() {
    let files = one_of_each();
    let assistant = assistant(&files).await;

    let unread = assistant.ask("export_statements", json!({})).await;

    assert_eq!(unread["pages_to_read"], 2);
    assert_eq!(unread["exports"], json!([]));
    assert_eq!(
        assistant.export(json!({})).await,
        json!({
            "exports": january(None),
            "saved_in": fs::canonicalize(files.folder("outbox")).unwrap(),
            "already_exported": [],
            "waiting": [
                {
                    "causes": ["pdf_unreadable"],
                    "first_day": null,
                    "last_day": null,
                    "question": "none"
                },
                {
                    "causes": ["balance_change_differs"],
                    "first_day": "2020-02-01",
                    "last_day": "2020-02-28",
                    "question": "not_possible"
                },
            ],
            "pages_to_read": 0,
            "files_not_opened": 0,
            "files_not_pdf": 2,
            "statement_gaps": []
        })
    );
    assert_eq!(file_names(&files.folder("outbox")).len(), 1);
}

#[tokio::test]
async fn files_that_are_not_read_are_counted() {
    let files = BankFiles::new();
    files.add_month(0);
    files.write("january.csv", "SYNTHETIC CSV");
    let elsewhere = files.folder("state").join("elsewhere.pdf");
    fs::write(&elsewhere, pdf_of(2)).unwrap();
    let link = files.folder("statements").join("link.pdf");
    symlink(&elsewhere, link).unwrap();

    let exported = assistant(&files).await.export(json!({})).await;

    assert_eq!(exported["waiting"], json!([]));
    assert_eq!(exported["files_not_opened"], 1);
    assert_eq!(exported["files_not_pdf"], 1);
}

#[tokio::test]
async fn a_recorded_statement_shows_its_days_and_what_was_not_exported() {
    let files = BankFiles::new();
    files.add_month(0);
    let assistant = assistant(&files).await;
    let recorded = |not_exported: usize| {
        json!([{
            "first_day": "2020-01-01",
            "last_day": "2020-01-28",
            "transactions": 2,
            "not_exported": not_exported
        }])
    };
    let statements = async || {
        let listed = assistant.ask("list_statements", json!({})).await;
        listed["recorded_statements"].clone()
    };

    let outbox = files.folder("outbox");
    fs::set_permissions(&outbox, Permissions::from_mode(0o500)).unwrap();
    assistant.export(json!({})).await;
    assert_eq!(statements().await, recorded(2));

    fs::set_permissions(&outbox, Permissions::from_mode(0o700)).unwrap();
    assistant.export(json!({})).await;
    assert_eq!(statements().await, recorded(0));
}

#[tokio::test]
async fn an_export_repeats_a_file_only_when_everything_is_asked_for() {
    let files = BankFiles::new();
    files.add_month(0);
    let assistant = assistant(&files).await;

    let first = assistant.export(json!({})).await;
    let again = assistant
        .ask("export_statements", json!({"scope": "new_and_corrected"}))
        .await;
    let everything = assistant
        .ask("export_statements", json!({"scope": "everything"}))
        .await;

    assert_eq!(first["exports"], january(None));
    assert_eq!(again["exports"], json!([]));
    assert_eq!(everything["exports"], january(None));
}

#[tokio::test]
async fn an_export_that_fails_says_why() {
    let files = BankFiles::new();
    files.add_month(0);
    let assistant = assistant(&files).await;
    assistant.export(json!({})).await;
    let outbox = files.folder("outbox");
    let exported = outbox.join(&file_names(&outbox)[0]);
    fs::write(exported, "something else").unwrap();

    let taken = assistant
        .ask("export_statements", json!({"scope": "everything"}))
        .await;
    fs::remove_dir_all(&outbox).unwrap();
    let missing = assistant
        .ask("export_statements", json!({"scope": "everything"}))
        .await;

    assert_eq!(taken["exports"], january(Some("file_name_taken")));
    assert_eq!(missing["exports"], january(Some("outbox_unavailable")));
}

#[tokio::test]
async fn a_forgotten_statement_keeps_its_days_only() {
    let files = BankFiles::new();
    files.add_month(0);
    let short = files.settings("retention = { hybrid = { days_after_export = 0 } }");
    let first = Assistant::connect(&short).await;
    first.export(json!({})).await;
    first.leave().await.unwrap();

    let second = Assistant::connect(&short).await;

    let listed = second.ask("list_statements", json!({})).await;
    assert_eq!(
        listed["recorded_statements"],
        json!([{
            "first_day": "2020-01-01",
            "last_day": "2020-01-28",
            "transactions": null,
            "not_exported": null
        }])
    );
    let everything = second
        .ask("export_statements", json!({"scope": "everything"}))
        .await;
    assert_eq!(everything["exports"], january(Some("details_forgotten")));
}

#[tokio::test]
async fn a_database_that_disappears_is_reported() {
    let files = BankFiles::new();
    files.add_month(0);
    let assistant = assistant(&files).await;
    let state = files.folder("state");
    let database = state.join(&file_names(&state)[0]);
    fs::write(database, "not a database").unwrap();

    for tool in ["list_statements", "read_pages", "export_statements"] {
        assert_eq!(
            assistant.refusal(tool, json!({})).await,
            json!({"error": "state_unavailable"}),
            "{tool}"
        );
    }
}
