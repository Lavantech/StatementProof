use serde_json::{Value, json};
use statementproof_application::AiProblem::{self, AnswerUnusable, Refused, Unavailable};
use statementproof_language_models::{NotALocalModel, OllamaModel};

use crate::fake_server::{FakeServer, Reply};
use crate::question::{ask, schema};

fn serve(details: Value, chat: Value) -> FakeServer {
    FakeServer::start(move |request| match request.path.as_str() {
        "/api/show" => Reply::ok(&details),
        "/api/chat" => Reply::ok(&chat),
        other => panic!("{other}"),
    })
}

fn chat(done_reason: &str) -> Value {
    json!({ "message": { "role": "assistant", "content": "{}" }, "done_reason": done_reason })
}

fn answer(server: &FakeServer) -> Result<String, AiProblem> {
    ask(&OllamaModel::new(&server.address(), "synthetic:1b").unwrap())
}

#[test]
fn a_local_model_is_asked_after_checking_where_it_runs() {
    let server = serve(json!({ "details": {} }), chat("stop"));

    assert_eq!(answer(&server), Ok("{}".to_owned()));

    let received = server.received();
    let paths: Vec<&str> = received
        .iter()
        .map(|request| request.path.as_str())
        .collect();
    assert_eq!(paths, ["/api/show", "/api/chat"]);
    assert_eq!(received[0].body, json!({ "model": "synthetic:1b" }));
    assert_eq!(
        received[1].body,
        json!({
            "model": "synthetic:1b",
            "messages": [
                { "role": "system", "content": "Read the page." },
                { "role": "user", "content": "1| SYNTHETIC" },
            ],
            "format": schema(),
            "stream": false,
            "truncate": false,
            "shift": false,
            "options": { "temperature": 0, "num_ctx": 16384 },
        })
    );
}

#[test]
fn a_model_that_ollama_forwards_elsewhere_never_sees_the_page() {
    for details in [
        json!({ "remote_host": "https://example.com:443" }),
        json!({ "remote_model": "synthetic-large" }),
    ] {
        let server = serve(details, chat("stop"));

        assert_eq!(answer(&server), Err(Refused));
        assert_eq!(server.received().len(), 1);
    }
}

#[test]
fn an_answer_that_was_cut_off_is_unusable() {
    for reply in [chat("length"), json!({ "message": { "content": "{}" } })] {
        assert_eq!(answer(&serve(json!({}), reply)), Err(AnswerUnusable));
    }
}

#[test]
fn a_model_that_is_not_installed_is_a_refusal() {
    let server = FakeServer::start(|_| {
        let body = json!({ "error": "model 'synthetic:1b' not found" });
        Reply::with_status(404, body.to_string())
    });

    assert_eq!(answer(&server), Err(Refused));
}

#[test]
fn a_stopped_ollama_is_an_outage() {
    let address = serve(json!({}), chat("stop")).address();

    assert_eq!(
        ask(&OllamaModel::new(&address, "synthetic").unwrap()),
        Err(Unavailable)
    );
}

#[test]
fn a_model_named_as_a_cloud_model_is_refused() {
    let new = |name| OllamaModel::new("http://127.0.0.1:11434", name).err();

    for name in ["synthetic:cloud", "synthetic:120b-cloud"] {
        assert_eq!(new(name), Some(NotALocalModel::Name));
    }
    for name in [
        "synthetic",
        "cloud",
        "synthetic-cloud:1b",
        "synthetic:latest",
    ] {
        assert_eq!(new(name), None);
    }
}

#[test]
fn only_this_computer_and_the_home_network_are_local() {
    let new = |address| OllamaModel::new(address, "synthetic").err();

    for address in [
        "http://127.0.0.1:11434",
        "http://[::1]:11434",
        "http://localhost:11434/",
        "http://ollama:11434",
        "https://models.home.arpa",
        "http://nas.local:11434",
        "http://NAS.LAN:11434",
        "http://host.docker.internal:11434",
        "http://10.0.0.5:11434",
        "http://192.168.1.5:11434",
        "http://[fd00::5]:11434",
    ] {
        assert_eq!(new(address), None, "{address}");
    }
    for address in [
        "http://8.8.8.8:11434",
        "http://[2001:db8::1]:11434",
        "http://134744072",
        "http://0x08080808",
        "http://example.com",
        "http://127.0.0.1.example.com",
        "http://local.example.com",
        "http://127.0.0.1@example.com",
        "ftp://127.0.0.1",
        "127.0.0.1:11434",
        "not an address",
        "",
    ] {
        assert_eq!(new(address), Some(NotALocalModel::Address), "{address}");
    }
}
