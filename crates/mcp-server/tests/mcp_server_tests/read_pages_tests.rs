use serde_json::{Value, json};
use statementproof_pdf_drawing::draw_pages;

use crate::assistant::{Assistant, Owner, accept, decline, ways_to_ask};
use crate::mood::Mood;
use crate::shown_forms::{export, exported, message, names, with_january, without_facts};
use crate::synthetic_statement::text_of;
use crate::written_reading::written_reading;

const MOST_TRIES: usize = 10;

fn wrong_reading(pages: &Value) -> Value {
    written_reading(pages, |lines| Mood::Invents.read(lines))
}

#[tokio::test]
async fn an_export_says_how_many_pages_wait_and_goes_on_after_they_are_read() {
    let files = with_january(&text_of(0));
    let assistant = Assistant::connect(&files.settings("home", "")).await;

    let unread = assistant.ask("export_statements", json!({})).await;
    let read = assistant.read_pages(Mood::Careful).await;
    let finished = assistant.ask("export_statements", json!({})).await;

    assert_eq!(unread["pages_to_read"], 1);
    assert_eq!(unread["exports"], json!([]));
    assert_eq!(unread["waiting"][0]["causes"], json!(["pages_not_read"]));
    assert_eq!(unread["waiting"][0]["question"], "none");
    assert_eq!(read, 1);
    assert_eq!(finished["pages_to_read"], 0);
    assert_eq!(finished["exports"], exported(2));
}

#[tokio::test]
async fn a_page_comes_with_codes_and_a_wrong_reading_is_explained_in_codes() {
    let files = with_january(&text_of(0));
    let assistant = Assistant::connect(&files.settings("home", "")).await;

    let first = assistant.ask("read_pages", json!({})).await;
    let page = first["pages"][0]["page"].clone();
    let second = assistant
        .ask("read_pages", wrong_reading(&first["pages"]))
        .await;

    assert_eq!(first["workspace"], "home");
    assert_eq!(first["pages"][0]["lines"][5], "6| Jan 3  Jan 4  W5 W6  A7");
    assert_eq!(
        (&first["accepted"], &first["pages_left"]),
        (&json!(0), &json!(0))
    );
    assert_eq!(second["accepted"], 0);
    assert_eq!(
        second["mistakes"],
        json!([{
            "page": page,
            "transaction": 1,
            "line": null,
            "mistake": "amount_not_printed"
        }])
    );
    assert_eq!(second["pages"], first["pages"]);
}

#[tokio::test]
async fn a_pdf_the_assistant_cannot_read_is_left_to_the_user() {
    for (way, answers) in ways_to_ask().into_iter().zip([
        |pages: &Value| json!({ "cannot_read": [pages[0]["page"]] }),
        wrong_reading,
    ]) {
        let files = with_january(&text_of(0));
        let owner = Owner::answering(|shown, _| match shown {
            0 => accept(json!({ "read_again": true })),
            _ => decline(),
        });
        let assistant = Assistant::connect_for(owner, &files.settings("home", ""), way).await;
        let mut pages = assistant.ask("read_pages", json!({})).await["pages"].take();
        for _ in 0..MOST_TRIES {
            if pages != json!([]) {
                pages = assistant.ask("read_pages", answers(&pages)).await["pages"].take();
            }
        }
        assert_eq!(pages, json!([]));

        let again = assistant.ask("export_statements", json!({})).await;
        assistant.read_pages(Mood::Careful).await;
        let finished = assistant.ask("export_statements", json!({})).await;

        let forms = assistant.forms();
        assert_eq!(forms.len(), 1);
        assert_eq!(names(&forms[0]), ["read_again"]);
        assert!(message(&forms[0]).contains("The assistant could not read every page"));
        assert_eq!(again["pages_to_read"], 1);
        assert_eq!(finished["exports"], exported(2));
    }
}

#[tokio::test]
async fn the_user_is_asked_only_after_every_page_is_read() {
    for way in ways_to_ask() {
        let files = with_january(&without_facts(0));
        let owner = Owner::answering(|_, _| decline());
        let assistant = Assistant::connect_for(owner, &files.settings("home", ""), way).await;
        assistant.read_pages(Mood::Careful).await;
        files.add_month("home", 1);

        let unread = assistant.ask("export_statements", json!({})).await;
        assert_eq!(assistant.forms(), Vec::<Value>::new());
        assistant.read_pages(Mood::Careful).await;
        let asked = assistant.ask("export_statements", json!({})).await;

        let questions = |result: &Value| {
            let waiting = result["waiting"].as_array().unwrap().iter();
            let mut questions: Vec<String> = waiting
                .map(|statement| statement["question"].as_str().unwrap().to_owned())
                .collect();
            questions.sort();
            questions
        };
        assert_eq!(questions(&unread), ["later", "none"]);
        assert_eq!(questions(&asked), ["not_answered"]);
        assert_eq!(assistant.forms().len(), 1);
        assert_eq!(asked["exports"].as_array().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn a_page_without_a_transaction_is_accepted_empty() {
    let [way, _] = ways_to_ask();
    let files = with_january("");
    let interest = "Total interest charges|$1.00";
    files.write("home", "january.pdf", draw_pages(&[&*text_of(0), interest]));

    let (result, forms) = export(&files, &[Mood::Careful], way, |_, _| decline()).await;

    assert_eq!(forms, Vec::<Value>::new());
    assert_eq!(result["exports"], exported(2));
}
