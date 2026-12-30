use std::time::{Duration, Instant};

use serde_json::{Value, json};
use ureq::Agent;
use ureq::Body;
use ureq::http::Response;

const PROTOCOL: &str = "2026-07-28";
const LONGEST_JOB: Duration = Duration::from_secs(60);

pub(crate) struct HttpAssistant {
    agent: Agent,
    server: String,
    key: String,
}

impl HttpAssistant {
    pub(crate) fn new(server: &str, key: &str) -> Self {
        Self {
            agent: Agent::config_builder()
                .http_status_as_error(false)
                .max_redirects(0)
                .build()
                .into(),
            server: server.to_owned(),
            key: key.to_owned(),
        }
    }

    pub(crate) fn call(&self, tool: &str, arguments: &Value) -> Response<Body> {
        self.agent
            .post(format!("{}/mcp", self.server))
            .header("accept", "application/json, text/event-stream")
            .header("authorization", format!("Bearer {}", self.key))
            .header("mcp-protocol-version", PROTOCOL)
            .header("mcp-method", "tools/call")
            .header("mcp-name", tool)
            .send_json(json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": tool,
                    "arguments": arguments,
                    "_meta": {
                        "io.modelcontextprotocol/protocolVersion": PROTOCOL,
                        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
                        "io.modelcontextprotocol/clientCapabilities": {},
                    },
                },
            }))
            .unwrap()
    }

    pub(crate) fn ask(&self, tool: &str, arguments: &Value) -> Value {
        let mut answer = self.call(tool, arguments);
        assert_eq!(answer.status(), 200);
        let mut answer: Value = answer.body_mut().read_json().unwrap();
        answer["result"]["structuredContent"].take()
    }

    pub(crate) fn process(&self) -> Value {
        self.ask("process_statements", &json!({}));
        let started = Instant::now();
        while started.elapsed() < LONGEST_JOB {
            let status = self.ask("get_status", &json!({}));
            if status["state"] != "running" {
                return status;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the job never finished");
    }
}
