use serde_json::json;
use statementproof_application::AiProblem::{self, AnswerUnusable, Declined, Refused, Unavailable};
use statementproof_language_models::AnthropicModel;

use crate::fake_server::{FakeServer, Reply};
use crate::question::{ask, synthetic_key};

const LARGEST_ANSWER: usize = 4 * 1024 * 1024;

fn answer_of_size(size: usize) -> String {
    let answer = json!({
        "content": [{ "type": "text", "text": "{}" }],
        "stop_reason": "end_turn",
    })
    .to_string();
    let padding = " ".repeat(size - answer.len());
    answer + &padding
}

fn problem_with(reply: impl Fn() -> Reply + Send + 'static) -> AiProblem {
    let server = FakeServer::start(move |_| reply());
    let model = AnthropicModel::at(&server.address(), "synthetic-model", synthetic_key());
    ask(&model).unwrap_err()
}

#[test]
fn a_busy_or_broken_service_is_an_outage() {
    for status in [408, 429, 500, 503, 529] {
        assert_eq!(
            problem_with(move || Reply::with_status(status, "{}")),
            Unavailable,
            "{status}"
        );
    }
}

#[test]
fn a_service_that_rejects_the_key_or_the_model_refuses() {
    for status in [401, 403, 404] {
        assert_eq!(
            problem_with(move || Reply::with_status(status, "{}")),
            Refused,
            "{status}"
        );
    }
}

#[test]
fn a_question_the_model_cannot_take_is_declined() {
    for status in [400, 413, 422] {
        assert_eq!(
            problem_with(move || Reply::with_status(status, "{}")),
            Declined,
            "{status}"
        );
    }
}

#[test]
fn a_redirect_is_never_followed() {
    let other = FakeServer::start(|_| Reply::with_status(200, "{}"));
    let address = other.address();

    for status in [302, 307] {
        let address = address.clone();
        let problem = problem_with(move || Reply {
            status,
            header: format!("Location: {address}/v1/messages\r\n"),
            body: String::new(),
        });
        assert_eq!(problem, Refused);
    }

    assert_eq!(other.received().len(), 0);
}

#[test]
fn an_answer_that_is_not_json_or_too_large_is_unusable() {
    assert_eq!(
        problem_with(|| Reply::with_status(200, "<html>")),
        AnswerUnusable
    );
    let too_large = || Reply::with_status(200, answer_of_size(LARGEST_ANSWER + 1));
    assert_eq!(problem_with(too_large), AnswerUnusable);
}

#[test]
fn a_large_answer_within_the_limit_is_read() {
    let server = FakeServer::start(|_| Reply::with_status(200, answer_of_size(LARGEST_ANSWER)));
    let model = AnthropicModel::at(&server.address(), "synthetic-model", synthetic_key());

    assert_eq!(ask(&model).unwrap(), "{}");
}
