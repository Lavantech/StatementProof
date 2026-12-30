use serde_json::json;

use crate::assistant::{Assistant, Owner, accept, ways_to_ask};
use crate::bank_files::BankFiles;
use crate::fake_ollama::{FakeOllama, Mood};
use crate::shown_forms::{message, names, read_and_export};
use crate::synthetic_statement::text_of;
use statementproof_pdf_drawing::draw_pages;

fn january_and_march() -> BankFiles {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    files.add_month("home", 2);
    files
}

#[tokio::test]
async fn a_missing_month_is_shown_with_balances_once_and_reported_until_it_is_added() {
    let february = json!([{
        "reason": "statement_missing",
        "first_day": "2020-01-29",
        "last_day": "2020-02-29"
    }]);
    let ollama = FakeOllama::start(Mood::Right);
    for way in ways_to_ask() {
        let files = january_and_march();
        let configuration = files.settings("home", &ollama.settings());
        let owner = Owner::answering(|_, _| accept(json!({})));
        let assistant = Assistant::connect_for(owner, &configuration, way).await;

        let first = assistant.ask("export_statements", json!({})).await;
        let second = assistant.ask("export_statements", json!({})).await;

        let forms = assistant.forms();
        assert_eq!(forms.len(), 1);
        assert_eq!(names(&forms[0]), Vec::<&str>::new());
        assert_eq!(
            message(&forms[0]),
            "These statements do not follow each other. They are exported all the same.\n\n\
            - Account ending in 1234, CAD: the statement up to 2020-01-28 closes with 699.75, and \
            the next one, from 2020-03-01, opens with 1,319.50. The statement for 2020-01-29 to \
            2020-02-29 seems to be missing."
        );
        assert_eq!(first["exports"].as_array().unwrap().len(), 2);
        assert_eq!(first["statement_gaps"], february);
        assert_eq!(second["statement_gaps"], february);

        files.add_month("home", 1);
        let complete = assistant.ask("export_statements", json!({})).await;
        let listed = assistant.ask("list_statements", json!({})).await;

        assert_eq!(complete["statement_gaps"], json!([]));
        assert_eq!(listed["workspaces"][0]["statement_gaps"], json!([]));
        assert_eq!(assistant.forms().len(), 1);
    }
}

#[tokio::test]
async fn statements_that_contradict_each_other_are_reported_with_the_days_they_meet() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let february = text_of(0)
        .replace("Jan 1, 2020 – Jan 28, 2020", "Jan 29, 2020 – Feb 28, 2020")
        .replace("\nJan ", "\nFeb ")
        .replace("|Jan ", "|Feb ");
    files.write("home", "february.pdf", draw_pages(&[&february]));

    let (result, forms) = read_and_export(&files, |_, _| accept(json!({}))).await;

    assert_eq!(
        result["statement_gaps"],
        json!([{
            "reason": "balances_contradict",
            "first_day": "2020-01-28",
            "last_day": "2020-01-29"
        }])
    );
    assert_eq!(result["exports"].as_array().unwrap().len(), 2);
    assert!(message(&forms[0]).ends_with(
        "opens with 80.00. Both balances should be the same. Compare the two statements."
    ));
}

#[tokio::test]
async fn files_that_no_answer_can_fix_and_gaps_are_named_together() {
    let files = january_and_march();
    files.write("home", "damaged.pdf", "%PDF-1.7 damaged");

    let (_, forms) = read_and_export(&files, |_, _| accept(json!({}))).await;

    let sections: Vec<&str> = message(&forms[0]).split("\n\n").collect();
    assert_eq!(forms.len(), 1);
    assert_eq!(sections.len(), 4);
    assert!(sections[1].starts_with("- \"damaged.pdf\": "));
    assert!(sections[3].starts_with("- Account ending in 1234"));
}
