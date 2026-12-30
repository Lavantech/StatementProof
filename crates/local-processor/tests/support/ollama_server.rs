use serde_json::{Value, json};

use crate::fake_server::{FakeServer, Reply};

pub(crate) fn ollama_server(answer: impl Fn(&str) -> Reply + Send + 'static) -> FakeServer {
    FakeServer::start(move |request| match request.path.as_str() {
        "/api/show" => Reply::ok(&json!({})),
        _ => answer(request.body["messages"][1]["content"].as_str().unwrap()),
    })
}

pub(crate) fn transactions(transactions: &[Value]) -> Reply {
    let content = json!({ "transactions": transactions }).to_string();
    Reply::ok(&json!({
        "message": { "role": "assistant", "content": content },
        "done_reason": "stop",
    }))
}
