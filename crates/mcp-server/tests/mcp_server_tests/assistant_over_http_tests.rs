use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, Response, StatusCode, header};
use serde_json::{Value, json};
use statementproof_local_processor::{Configuration, HomeAddress, LocalProcessor};
use statementproof_mcp_server::{
    ASSISTANT_PATH, AssistantKey, assistant_router, make_assistant_key,
};
use tower::ServiceExt;

use crate::bank_files::BankFiles;

const LARGEST_ANSWER: usize = 1 << 20;
const NAS: &str = "nas.example.com";

struct Server {
    router: Router,
    key: String,
}

impl Server {
    fn new(files: &BankFiles) -> Self {
        let configuration = Configuration::parse(&files.settings("home", "")).unwrap();
        let processor = Arc::new(LocalProcessor::open(&configuration).unwrap());
        let key_file = files.folder("home", "assistant-key");
        let key = make_assistant_key(&key_file).unwrap();
        let address = HomeAddress::parse(&format!("https://{NAS}"));
        let kept = AssistantKey::read(&key_file).unwrap();
        Self {
            router: assistant_router(processor, kept, address.as_ref()),
            key,
        }
    }

    async fn send(
        &self,
        headers: &[(header::HeaderName, &str)],
        message: &Value,
    ) -> Response<Body> {
        let request = Request::builder()
            .method(Method::POST)
            .uri(ASSISTANT_PATH)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream");
        let request = headers.iter().fold(request, |request, (name, value)| {
            request.header(name, *value)
        });
        let request = request.body(Body::from(message.to_string())).unwrap();
        self.router.clone().oneshot(request).await.unwrap()
    }

    async fn ask(&self, message: &Value) -> Value {
        let key = format!("Bearer {}", self.key);
        let answer = self
            .send(
                &[(header::HOST, NAS), (header::AUTHORIZATION, &key)],
                message,
            )
            .await;
        assert_eq!(answer.status(), StatusCode::OK);
        assert_eq!(answer.headers()[header::CONTENT_TYPE], "application/json");
        serde_json::from_slice(&read(answer).await).unwrap()
    }
}

async fn read(answer: Response<Body>) -> Vec<u8> {
    let body = to_bytes(answer.into_body(), LARGEST_ANSWER).await;
    body.unwrap().to_vec()
}

fn call(tool: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": tool, "arguments": {} },
    })
}

#[tokio::test]
async fn an_assistant_with_the_key_uses_the_same_tools() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let server = Server::new(&files);

    let introduction = server
        .ask(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "0" },
            },
        }))
        .await;
    assert_eq!(
        introduction["result"]["serverInfo"]["name"],
        "statementproof"
    );

    let started = server.ask(&call("process_statements")).await;
    assert_eq!(started["result"]["structuredContent"]["total"], 1);
    let status = loop {
        let status = server.ask(&call("get_status")).await["result"]["structuredContent"].take();
        if status["state"] != "running" {
            break status;
        }
    };
    assert_eq!(status["state"], "finished");
    assert_eq!(status["recorded"], 1);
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
        let mut headers = vec![(header::HOST, NAS)];
        headers.extend(key.map(|key| (header::AUTHORIZATION, key)));
        let answer = server.send(&headers, &call("list_statements")).await;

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
    let with_key = |host| vec![(header::HOST, host), (header::AUTHORIZATION, &*key)];

    for host in [NAS, "nas.example.com:443", "localhost:8420"] {
        let answer = server.send(&with_key(host), &call("list_statements")).await;
        assert_eq!(answer.status(), StatusCode::OK, "{host}");
    }
    for host in ["192.168.1.5:8420", "other.example.com"] {
        let answer = server.send(&with_key(host), &call("list_statements")).await;
        assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{host}");
    }
    let mut from_a_page = with_key(NAS);
    from_a_page.push((header::ORIGIN, "https://nas.example.com"));
    let answer = server.send(&from_a_page, &call("list_statements")).await;
    assert_eq!(answer.status(), StatusCode::FORBIDDEN);
}
