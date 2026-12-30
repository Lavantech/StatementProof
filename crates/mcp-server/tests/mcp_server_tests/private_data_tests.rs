use crate::assistant::Assistant;
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::shown_forms::without_facts;
use crate::synthetic_statement::text_of;
use serde_json::json;
use statementproof_pdf_drawing::draw_pages;

#[tokio::test]
async fn no_answer_contains_statement_data_file_names_or_folders() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files.add_month("home", 3);
    let differs = text_of(1) + "\nFeb 20|Feb 21|SYNTHETIC EXTRA|$4.26";
    files.write("home", "differs-1234.pdf", draw_pages(&[differs]));
    files.write("home", "alone-1234.pdf", draw_pages(&[without_facts(2)]));
    files.write("home", "notes-1234.csv", "SYNTHETIC NOTES");
    let ollama = FakeOllama::start(Mood::Right);
    let assistant = Assistant::connect(&files.settings("home", &ollama.settings())).await;

    let mut answers = vec![assistant.call("process_statements", json!({})).await];
    assert_eq!(assistant.finish_job().await["needs_review"], 2);
    for (tool, arguments) in [
        ("get_status", json!({})),
        ("list_review_items", json!({})),
        ("list_statements", json!({})),
        ("export_statements", json!({})),
        ("export_statements", json!({"scope": "everything"})),
        ("export_statements", json!({"formats": ["csv", "xlsx"]})),
        ("list_statements", json!({})),
        ("get_status", json!({"job_id": "4.25"})),
        ("export_statements", json!({"workspace": "4.25"})),
    ] {
        answers.push(assistant.call(tool, arguments).await);
    }

    let listed = answers[4]["structuredContent"].to_string();
    assert!(listed.contains("statement_missing"));
    for answer in answers {
        let structured = &answer["structuredContent"];
        let mut seen = format!("{structured} {}", answer["content"]);
        if let Some(random) = structured["job_id"].as_str() {
            seen = seen.replace(random, "job");
        }
        for hidden in [
            "1234",
            "4.25",
            "4.26",
            "425",
            "615",
            "699",
            "80.00",
            "1,939",
            "2,559",
            "CAFE",
            "SHOP",
            "EXTRA",
            "NOTES",
            "notes-",
            "synthetic",
            "differs-",
            "alone-",
            ".csv",
            ".pdf",
            ".ofx",
            ".xlsx",
            "statements/",
            "outbox/",
            "CAD",
        ] {
            assert!(!seen.contains(hidden), "{hidden} in {seen}");
        }
    }
}
