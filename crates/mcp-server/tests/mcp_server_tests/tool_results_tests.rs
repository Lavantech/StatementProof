use std::fs;
use std::os::unix::fs::symlink;

use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::full_disk::{accept_results, refuse_results};
use crate::synthetic_statement::{csv_of, pdf_of};
use serde_json::{Value, json};

fn with_an_extra_row(month: usize) -> String {
    format!(
        "{}2020-02-20,2020-02-21,SYNTHETIC EXTRA,1.00,\n",
        csv_of(month)
    )
}

fn one_of_each() -> BankFiles {
    let files = BankFiles::new(&["home", "unread"]);
    files.add_month("home", 0);
    files.write("home", "copy.csv", csv_of(0));
    files.write("home", "differs.csv", with_an_extra_row(1));
    files.write("home", "differs.pdf", pdf_of(1));
    files.write("home", "alone.csv", csv_of(30));
    files.write("home", "alone.pdf", pdf_of(50));
    files.write("home", "notes.txt", "SYNTHETIC NOTES");
    files
}

async fn assistant(files: &BankFiles) -> Assistant {
    Assistant::connect(&files.settings("home", "")).await
}

async fn processed(files: &BankFiles) -> Assistant {
    let assistant = assistant(files).await;
    assistant.ask("process_statements", json!({})).await;
    assistant.finish_job().await;
    assistant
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
async fn a_job_that_cannot_save_its_results_says_why() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let assistant = assistant(&files).await;
    refuse_results(&files, "home");
    assistant.ask("process_statements", json!({})).await;

    let stopped = assistant.finish_job().await;

    assert_eq!(stopped["state"], "interrupted");
    assert_eq!(stopped["stopped_by"], "state_unavailable");
    let exported = assistant.ask("export_statements", json!({})).await;
    assert_eq!(exported["state"], "interrupted");
    assert_eq!(exported["stopped_by"], "state_unavailable");
    assert_eq!(exported["exports"], json!([]));
    accept_results(&files, "home");
    assistant.ask("process_statements", json!({})).await;
    let finished = assistant.finish_job().await;
    assert_eq!(finished["state"], "finished");
    assert_eq!(finished["stopped_by"], Value::Null);
}

#[tokio::test]
async fn the_files_are_counted_by_what_can_be_done_with_them() {
    let files = one_of_each();
    files.write("unread", "damaged.pdf", "%PDF-1.7 damaged");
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
                    "csv_with_pdf": 2,
                    "csv_without_pdf": 1,
                    "pdf_without_csv": 1,
                    "needs_review": 0,
                    "exact_copies": 1,
                    "refused": 0,
                    "other": 1
                },
                "recorded_statements": [],
                "statement_gaps": []
            },
            {
                "workspace": "unread",
                "files": {
                    "csv_with_pdf": 0,
                    "csv_without_pdf": 0,
                    "pdf_without_csv": 0,
                    "needs_review": 1,
                    "exact_copies": 0,
                    "refused": 1,
                    "other": 0
                },
                "recorded_statements": [],
                "statement_gaps": []
            }
        ]})
    );
}

#[tokio::test]
async fn a_bulk_job_reports_counts_and_a_blocked_statement_stops_nothing() {
    let files = one_of_each();
    let assistant = assistant(&files).await;

    let started = assistant.ask("process_statements", json!({})).await;
    let finished = assistant.finish_job().await;

    let job_id = started["job_id"].as_str().unwrap();
    assert_eq!(
        started,
        json!({
            "workspace": "home",
            "job_id": job_id,
            "total": 4,
            "is_continued": false,
            "leaves_out_new_files": false
        })
    );
    assert_eq!(
        finished,
        json!({
            "workspace": "home",
            "job_id": job_id,
            "state": "finished",
            "total": 4,
            "finished": 4,
            "recorded": 1,
            "unchanged": 0,
            "corrected": 0,
            "needs_review": 3,
            "stopped_by": null
        })
    );
    let waiting = |[first_day, last_day]: [&str; 2], question: &str, causes: &[&str]| {
        json!({
            "causes": causes,
            "first_day": first_day,
            "last_day": last_day,
            "question": question
        })
    };
    let differs = ["csv_row_not_on_pdf", "balance_change_differs"];
    assert_eq!(
        assistant.ask("export_statements", json!({})).await,
        json!({
            "workspace": "home",
            "state": "finished",
            "stopped_by": null,
            "exports": january(None),
            "waiting": [
                waiting(["2022-07-04", "2022-07-16"], "not_possible", &["pdf_missing"]),
                waiting(["2024-03-01", "2024-03-28"], "none", &["ai_needed"]),
                waiting(["2020-02-01", "2020-02-28"], "none", &differs),
            ],
            "rows_left_out": [],
            "files_not_opened": 0,
            "statement_gaps": []
        })
    );
    assert_eq!(file_names(&files.folder("home", "outbox")).len(), 1);
}

#[tokio::test]
async fn a_statement_that_waits_for_the_user_is_listed_with_its_reasons() {
    let files = BankFiles::new(&["home"]);
    files.write("home", "differs.csv", with_an_extra_row(1));
    files.write("home", "differs.pdf", pdf_of(1));
    let assistant = processed(&files).await;
    let job_id = assistant.ask("get_status", json!({})).await["job_id"].clone();

    let listed = assistant.ask("list_review_items", json!({"job_id": job_id}));

    assert_eq!(
        listed.await,
        json!({
            "workspace": "home",
            "job_id": job_id,
            "items": [{
                "item": 1,
                "causes": ["csv_row_not_on_pdf", "balance_change_differs"]
            }],
            "rows_left_out": 0,
            "files_not_opened": 0
        })
    );
}

#[tokio::test]
async fn rows_and_files_that_no_statement_holds_are_counted() {
    let files = BankFiles::new(&["home"]);
    let february = csv_of(1);
    let (_, its_rows) = february.split_once('\n').unwrap();
    files.write("home", "two-months.csv", csv_of(0) + its_rows);
    files.write("home", "january.pdf", pdf_of(0));
    let elsewhere = files.folder("home", "state").join("elsewhere.csv");
    fs::write(&elsewhere, csv_of(2)).unwrap();
    symlink(
        &elsewhere,
        files.folder("home", "statements").join("link.csv"),
    )
    .unwrap();
    let assistant = processed(&files).await;

    let listed = assistant.ask("list_review_items", json!({})).await;

    assert_eq!(listed["items"], json!([]));
    assert_eq!(listed["rows_left_out"], json!(2));
    assert_eq!(listed["files_not_opened"], json!(1));
    let exported = assistant.ask("export_statements", json!({})).await;
    assert_eq!(
        exported["rows_left_out"],
        json!([{ "rows": 2, "first_day": "2020-02-04", "last_day": "2020-02-16" }])
    );
    assert_eq!(exported["files_not_opened"], json!(1));
}

#[tokio::test]
async fn a_recorded_statement_shows_its_days_and_what_was_not_exported() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let assistant = processed(&files).await;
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

    let before = statements().await;
    assistant.ask("export_statements", json!({})).await;

    assert_eq!(before, recorded(2));
    assert_eq!(statements().await, recorded(0));
}

#[tokio::test]
async fn later_jobs_count_unchanged_and_corrected_statements() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files.add_month("home", 1);
    let assistant = processed(&files).await;
    let first = assistant.ask("get_status", json!({})).await["job_id"].clone();
    files.write(
        "home",
        "synthetic-card-1234-1.csv",
        csv_of(1).replace("SYNTHETIC SHOP", "SYNTHETIC SHOP NORTH"),
    );

    assistant.ask("process_statements", json!({})).await;
    let second = assistant.finish_job().await;

    assert_eq!(
        [
            &second["recorded"],
            &second["unchanged"],
            &second["corrected"]
        ],
        [0, 1, 1]
    );
    let earlier = assistant.ask("get_status", json!({"job_id": first})).await;
    assert_eq!(
        [
            &earlier["recorded"],
            &earlier["unchanged"],
            &earlier["corrected"]
        ],
        [2, 0, 0]
    );
}

#[tokio::test]
async fn an_export_repeats_a_file_only_when_everything_is_asked_for() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let assistant = processed(&files).await;

    let first = assistant.ask("export_statements", json!({})).await;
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
    let assistant = processed(&files).await;
    assistant.ask("export_statements", json!({})).await;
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
    first.ask("process_statements", json!({})).await;
    first.finish_job().await;
    first.ask("export_statements", json!({})).await;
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
    let assistant = processed(&files).await;
    let state = files.folder("home", "state");
    let database = state.join(&file_names(&state)[0]);
    fs::write(database, "not a database").unwrap();

    for tool in [
        "list_statements",
        "process_statements",
        "get_status",
        "list_review_items",
        "export_statements",
    ] {
        assert_eq!(
            assistant.refusal(tool, json!({})).await,
            json!({"error": "state_unavailable"}),
            "{tool}"
        );
    }
}
