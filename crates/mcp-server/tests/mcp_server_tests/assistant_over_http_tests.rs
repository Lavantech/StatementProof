use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, Response, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use statementproof_local_processor::{Configuration, HomeAddress, LocalProcessor};
use statementproof_mcp_server::{
    ASSISTANT_PATH, AssistantKey, assistant_router, make_assistant_key,
};
use tower::ServiceExt;

use crate::bank_files::BankFiles;
use crate::printed_rows::read_rows;
use crate::shown_forms::{january, with_january, without_facts};
use crate::written_reading::written_reading;

const LARGEST_ANSWER: usize = 1 << 20;
const MOST_PAGES: usize = 1_000;
const NEWEST: &str = "2026-07-28";
const NAS: &str = "nas.example.com";

struct Server {
    router: Router,
    key: String,
}

impl Server {
    fn new(files: &BankFiles) -> Self {
        let settings = files.settings("home", "");
        let configuration = Configuration::parse(&settings).unwrap();
        let processor = Arc::new(LocalProcessor::open(&configuration).unwrap());
        let key_file = files.folder("home", "assistant-key");
        let key = make_assistant_key(&key_file).unwrap();
        let address = HomeAddress::parse(&format!("https://{NAS}"));
        let kept = AssistantKey::read(&key_file).unwrap();
        Self {
            router: assistant_router(processor, configuration.assistant, kept, address.as_ref()),
            key,
        }
    }

    async fn send(&self, headers: &[(&str, &str)], message: &Value) -> Response<Body> {
        let request = Request::builder()
            .method(Method::POST)
            .uri(ASSISTANT_PATH)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream");
        let request = headers.iter().fold(request, |request, (name, value)| {
            request.header(*name, *value)
        });
        let request = request.body(Body::from(message.to_string())).unwrap();
        self.router.clone().oneshot(request).await.unwrap()
    }

    async fn call(&self, tool: &str, more: Value) -> Value {
        let key = format!("Bearer {}", self.key);
        let mut headers = vec![("host", NAS), ("authorization", &key)];
        headers.extend(headers_for(tool));
        let answer = self.send(&headers, &call(tool, more)).await;
        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(answer.headers()[header::CONTENT_TYPE], "application/json");
        let answer: Value = serde_json::from_slice(&read(answer).await).unwrap();
        answer["result"].clone()
    }
}

impl Server {
    async fn read_pages(&self) {
        let nothing = json!({ "readings": [] });
        let mut reading = nothing;
        for _ in 0..MOST_PAGES {
            let more = json!({ "arguments": reading });
            let result = self.call("read_pages", more).await["structuredContent"].take();
            if result["pages"] == json!([]) {
                return;
            }
            reading = written_reading(&result["pages"], read_rows);
        }
        panic!("the pages never end");
    }
}

struct Session<'a> {
    server: &'a Server,
    key: String,
    id: String,
}

impl<'a> Session<'a> {
    async fn start(server: &'a Server) -> Self {
        let mut session = Self {
            server,
            key: format!("Bearer {}", server.key),
            id: String::new(),
        };
        let mut introduction = session
            .send(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": { "elicitation": {} },
                    "clientInfo": { "name": "test", "version": "0" },
                },
            }))
            .await;
        let id = introduction.headers()["mcp-session-id"].to_str().unwrap();
        id.clone_into(&mut session.id);
        let introduction = next_message(introduction.body_mut()).await;
        assert_eq!(
            introduction["result"]["serverInfo"]["name"],
            "statementproof"
        );
        let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert_eq!(session.send(&ready).await.status(), StatusCode::ACCEPTED);
        session
    }

    async fn send(&self, message: &Value) -> Response<Body> {
        let mut headers = vec![("host", NAS), ("authorization", &*self.key)];
        if !self.id.is_empty() {
            headers.push(("mcp-session-id", &self.id));
        }
        self.server.send(&headers, message).await
    }
}

async fn read(answer: Response<Body>) -> Vec<u8> {
    let body = to_bytes(answer.into_body(), LARGEST_ANSWER).await;
    body.unwrap().to_vec()
}

async fn next_message(stream: &mut Body) -> Value {
    let mut received = String::new();
    loop {
        let frame = stream.frame().await.unwrap().unwrap();
        received += str::from_utf8(&frame.into_data().unwrap()).unwrap();
        let message = received
            .split_inclusive("\n\n")
            .filter(|event| event.ends_with("\n\n"))
            .flat_map(str::lines)
            .filter_map(|line| line.strip_prefix("data:"))
            .find_map(|data| serde_json::from_str(data).ok());
        if let Some(message) = message {
            return message;
        }
    }
}

fn call(tool: &str, more: Value) -> Value {
    let mut call = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": tool,
            "arguments": {},
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": NEWEST,
                "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
                "io.modelcontextprotocol/clientCapabilities": { "elicitation": { "form": {} } },
            },
        },
    });
    let more = more.as_object().unwrap().clone();
    call["params"].as_object_mut().unwrap().extend(more);
    call
}

fn headers_for(tool: &str) -> [(&str, &str); 3] {
    [
        ("mcp-protocol-version", NEWEST),
        ("mcp-method", "tools/call"),
        ("mcp-name", tool),
    ]
}

fn answered() -> Value {
    json!({ "action": "accept", "content": january() })
}

#[tokio::test]
async fn an_assistant_with_the_key_uses_the_same_tools() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let server = Server::new(&files);

    server.read_pages().await;
    let exported = server.call("export_statements", json!({})).await;

    let exports = &exported["structuredContent"]["exports"];
    assert_eq!(exports[0]["transactions"], 2);
}

#[tokio::test]
async fn an_answer_reaches_an_export_over_http() {
    let files = with_january(&without_facts(0));
    let server = Server::new(&files);
    server.read_pages().await;

    let asked = server.call("export_statements", json!({})).await;
    assert_eq!(asked["resultType"], "input_required");
    let forms = asked["inputRequests"].as_object().unwrap();
    let answers: Value = forms
        .keys()
        .map(|form| (form.clone(), answered()))
        .collect();
    let more = json!({ "inputResponses": answers, "requestState": asked["requestState"] });
    let result = server.call("export_statements", more).await;

    assert_eq!(forms.len(), 1);
    assert_eq!(result["structuredContent"]["exports"][0]["transactions"], 2);
}

#[tokio::test]
async fn an_older_assistant_shows_the_form_during_the_export() {
    let files = with_january(&without_facts(0));
    let server = Server::new(&files);
    server.read_pages().await;
    let session = Session::start(&server).await;

    let mut export = session
        .send(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "export_statements", "arguments": {} },
        }))
        .await;
    let form = next_message(export.body_mut()).await;
    assert_eq!(form["method"], "elicitation/create");
    let answer = json!({ "jsonrpc": "2.0", "id": form["id"], "result": answered() });
    let received = session.send(&answer).await.status();
    let result = next_message(export.body_mut()).await;

    assert_eq!(received, StatusCode::ACCEPTED);
    assert_eq!(result["id"], 2);
    let exports = &result["result"]["structuredContent"]["exports"];
    assert_eq!(exports[0]["transactions"], 2);
}

#[tokio::test]
async fn nobody_gets_in_without_the_key() {
    let files = BankFiles::new(&["home"]);
    let server = Server::new(&files);
    let as_password = format!("Basic {}", server.key);
    let changed = format!("Bearer {}0", server.key);

    for key in [
        None,
        Some("Bearer "),
        Some(&*server.key),
        Some(&as_password),
        Some(&changed),
    ] {
        let mut headers = vec![("host", NAS)];
        headers.extend(key.map(|key| ("authorization", key)));
        let answer = server
            .send(&headers, &call("list_statements", json!({})))
            .await;

        assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(answer.headers()[header::WWW_AUTHENTICATE], "Bearer");
        assert!(read(answer).await.is_empty());
    }
}

#[tokio::test]
async fn another_host_name_and_a_web_page_are_refused() {
    let files = BankFiles::new(&["home"]);
    let server = Server::new(&files);
    let key = format!("bearer {}", server.key);
    let with_key = |host| {
        let mut headers = vec![("host", host), ("authorization", &*key)];
        headers.extend(headers_for("list_statements"));
        headers
    };
    let question = call("list_statements", json!({}));

    for host in [NAS, "nas.example.com:443", "localhost:8420"] {
        let answer = server.send(&with_key(host), &question).await;
        assert_eq!(answer.status(), StatusCode::OK, "{host}");
    }
    for host in ["192.168.1.5:8420", "other.example.com"] {
        let answer = server.send(&with_key(host), &question).await;
        assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{host}");
    }
    let mut from_a_page = with_key(NAS);
    from_a_page.push(("origin", "https://nas.example.com"));
    let answer = server.send(&from_a_page, &question).await;
    assert_eq!(answer.status(), StatusCode::FORBIDDEN);
}
