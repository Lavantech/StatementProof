use serde_json::{Value, json};
use statementproof_application::AiProblem::{self, AnswerUnusable, Declined};
use statementproof_language_models::AnthropicModel;

use crate::fake_server::{FakeServer, Reply};
use crate::question::{SYNTHETIC_KEY, ask, schema, synthetic_key};

fn answer(reply: &Value) -> (Result<String, AiProblem>, FakeServer) {
    let reply = reply.clone();
    let server = FakeServer::start(move |_| Reply::ok(&reply));
    let model = AnthropicModel::at(&server.address(), "synthetic-model", synthetic_key());
    (ask(&model), server)
}

fn stopped(reason: &str) -> Value {
    json!({
        "stop_reason": reason,
        "content": [
            { "type": "thinking", "thinking": "" },
            { "type": "text", "text": "Reading the page." },
            { "type": "text", "text": "{}" },
        ],
    })
}

#[test]
fn a_question_is_sent_with_the_key_and_the_answer_is_read() {
    let (answer, server) = answer(&stopped("end_turn"));

    assert_eq!(answer, Ok("{}".to_owned()));
    let received = server.received();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].path, "/v1/messages");
    assert_eq!(received[0].header("x-api-key"), Some(SYNTHETIC_KEY));
    assert_eq!(received[0].header("anthropic-version"), Some("2026-10-21"));
    assert_eq!(
        received[0].body,
        json!({
            "model": "synthetic-model",
            "max_tokens": 16000,
            "system": "Read the page.",
            "messages": [{ "role": "user", "content": "1| SYNTHETIC" }],
            "output_config": { "format": { "type": "json_schema", "schema": schema() } },
        })
    );
}

#[test]
fn only_a_finished_answer_is_used() {
    assert_eq!(answer(&stopped("refusal")).0, Err(Declined));
    for reason in ["max_tokens", "schema_enforcement_failed", "tool_use"] {
        assert_eq!(answer(&stopped(reason)).0, Err(AnswerUnusable));
    }
    for reply in [
        json!({ "stop_reason": null, "content": [] }),
        json!({ "stop_reason": "end_turn", "content": [{ "type": "thinking" }] }),
    ] {
        assert_eq!(answer(&reply).0, Err(AnswerUnusable));
    }
}
