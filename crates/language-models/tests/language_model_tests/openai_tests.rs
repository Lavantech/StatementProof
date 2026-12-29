use serde_json::{Value, json};
use statementproof_application::AiProblem::{self, AnswerUnusable, Declined};
use statementproof_language_models::OpenAiModel;

use crate::fake_server::{FakeServer, Reply};
use crate::question::{SYNTHETIC_KEY, ask, schema, synthetic_key};

fn answer(reply: &Value) -> (Result<String, AiProblem>, FakeServer) {
    let reply = reply.clone();
    let server = FakeServer::start(move |_| Reply::ok(&reply));
    let model = OpenAiModel::at(&server.address(), "synthetic-model", synthetic_key());
    (ask(&model), server)
}

fn completed(content: Value) -> Value {
    json!({
        "status": "completed",
        "output": [
            { "type": "reasoning", "summary": [] },
            { "type": "message", "content": [{ "type": "annotation" }, content] },
        ],
    })
}

#[test]
fn a_question_asks_the_provider_not_to_keep_it() {
    let (answer, server) = answer(&completed(json!({ "type": "output_text", "text": "{}" })));

    assert_eq!(answer, Ok("{}".to_owned()));
    let received = server.received();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].path, "/v1/responses");
    assert_eq!(
        received[0].header("authorization"),
        Some(format!("Bearer {SYNTHETIC_KEY}").as_str())
    );
    assert_eq!(
        received[0].body,
        json!({
            "model": "synthetic-model",
            "instructions": "Read the page.",
            "input": "1| SYNTHETIC",
            "store": false,
            "max_output_tokens": 16000,
            "text": { "format": {
                "type": "json_schema",
                "name": "synthetic_question",
                "strict": true,
                "schema": schema(),
            } },
        })
    );
}

#[test]
fn a_refusal_is_not_an_answer() {
    let (answer, _) = answer(&completed(json!({ "type": "refusal", "refusal": "No." })));

    assert_eq!(answer, Err(Declined));
}

#[test]
fn an_incomplete_or_empty_answer_is_unusable() {
    let mut incomplete = completed(json!({ "type": "output_text", "text": "{}" }));
    incomplete["status"] = json!("incomplete");
    for reply in [
        incomplete,
        json!({ "status": "completed", "output": [] }),
        json!({ "status": "completed" }),
    ] {
        assert_eq!(answer(&reply).0, Err(AnswerUnusable));
    }
}
