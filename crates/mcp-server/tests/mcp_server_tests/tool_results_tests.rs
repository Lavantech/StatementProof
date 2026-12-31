use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::full_disk::{accept_results, refuse_results};
use crate::mood::Mood;
use crate::synthetic_statement::{pdf_of, text_of};
use serde_json::{Value, json};
use statementproof_pdf_drawing::draw_pages;

fn with_a_wrong_balance(month: usize) -> Vec<u8> {
    draw_pages(&[text_of(month).replace("$615.50", "$616.50")])
}

fn one_of_each() -> BankFiles {
    let files = BankFiles::new(&["home", "unread"]);
    files.add_month("home", 0);
    files.write("home", "copy.pdf", pdf_of(0));
    files.write("home", "damaged.pdf", "%PDF-1.7 damaged");
    files.write("home", "differs.pdf", with_a_wrong_balance(1));
    files.write("home", "notes.txt", "SYNTHETIC NOTES");
    files.write("home", "january.csv", "SYNTHETIC CSV");
    files
}

async fn assistant(files: &BankFiles) -> Assistant {
    Assistant::connect(&files.settings("home", "")).await
}

fn january(problem: Option<&str>) -> Value {
    json!([{
        "first_day": "2020-01-01",
        "last_day": "2020-01-28",
        "format": "ofx",
        "transactions": if problem.is_none() { 2 } else { 0 },
        "problem": problem
    }])
}

#[tokio::test]
async fn results_that_cannot_be_saved_are_reported() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let assistant = assistant(&files).await;
    assistant.read_pages(Mood::Careful).await;
    refuse_results(&files, "home");

    assert_eq!(
        assistant.refusal("export_statements", json!({})).await,
        json!({"error": "state_unavailable"})
    );
    accept_results(&files, "home");
    let result = assistant.ask("export_statements", json!({})).await;
    assert_eq!(result["exports"], january(None));
}

#[tokio::test]
async fn the_files_are_counted_by_what_can_be_done_with_them() {
    let files = one_of_each();
    let link = files.folder("unread", "statements").join("linked.pdf");
    symlink("/etc/hosts", link).unwrap();
    let both = format!(
        "{}{}",
        files.settings("home", ""),
        files.settings("unread", "")
    );
    let assistant = Assistant::connect(&both).await;

    assert_eq!(
        assistant.ask("list_statements", json!({})).await,
        json!({"workspaces": [
            {
                "workspace": "home",
                "files": {
                    "pdf": 3,
                    "exact_copies": 1,
                    "not_opened": 0,
                    "not_pdf": 2
                },
                "recorded_statements": [],
                "statement_gaps": []
            },
            {
                "workspace": "unread",
                "files": {
                    "pdf": 0,
                    "exact_copies": 0,
                    "not_opened": 1,
                    "not_pdf": 0
                },
                "recorded_statements": [],
                "statement_gaps": []
            }
        ]})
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
            "workspace": "home",
            "exports": january(None),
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
    assert_eq!(file_names(&files.folder("home", "outbox")).len(), 1);
}

#[tokio::test]
async fn files_that_are_not_read_are_counted() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files.write("home", "january.csv", "SYNTHETIC CSV");
    let elsewhere = files.folder("home", "state").join("elsewhere.pdf");
    fs::write(&elsewhere, pdf_of(2)).unwrap();
    let link = files.folder("home", "statements").join("link.pdf");
    symlink(&elsewhere, link).unwrap();

    let exported = assistant(&files).await.export(json!({})).await;

    assert_eq!(exported["waiting"], json!([]));
    assert_eq!(exported["files_not_opened"], 1);
    assert_eq!(exported["files_not_pdf"], 1);
}

#[tokio::test]
async fn a_recorded_statement_shows_its_days_and_what_was_not_exported() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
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
        listed["workspaces"][0]["recorded_statements"].clone()
    };

    let outbox = files.folder("home", "outbox");
    fs::set_permissions(&outbox, Permissions::from_mode(0o500)).unwrap();
    assistant.export(json!({})).await;
    assert_eq!(statements().await, recorded(2));

    fs::set_permissions(&outbox, Permissions::from_mode(0o700)).unwrap();
    assistant.export(json!({})).await;
    assert_eq!(statements().await, recorded(0));
}

#[tokio::test]
async fn an_export_repeats_a_file_only_when_everything_is_asked_for() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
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
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let assistant = assistant(&files).await;
    assistant.export(json!({})).await;
    let outbox = files.folder("home", "outbox");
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
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let short = files.settings("home", "retention = { hybrid = { days_after_export = 0 } }");
    let first = Assistant::connect(&short).await;
    first.export(json!({})).await;
    first.leave().await.unwrap();

    let second = Assistant::connect(&short).await;

    let listed = second.ask("list_statements", json!({})).await;
    assert_eq!(
        listed["workspaces"][0]["recorded_statements"],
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
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let assistant = assistant(&files).await;
    let state = files.folder("home", "state");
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
