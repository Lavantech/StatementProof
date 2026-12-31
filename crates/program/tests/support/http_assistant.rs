use serde_json::{Value, json};
use ureq::Agent;
use ureq::Body;
use ureq::http::Response;

use crate::printed_rows::read_rows;
use crate::written_reading::written_reading;

const PROTOCOL: &str = "2026-07-28";
const MOST_PAGES: usize = 1_000;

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

    pub(crate) fn read_every_page(&self) -> usize {
        let mut pages_read = 0;
        let mut answer = self.ask("read_pages", &json!({}));
        while answer["pages"] != json!([]) {
            assert!(pages_read < MOST_PAGES, "the pages never end");
            pages_read += answer["pages"].as_array().unwrap().len();
            let reading = written_reading(&answer["pages"], read_rows);
            answer = self.ask("read_pages", &reading);
        }
        pages_read
    }

    pub(crate) fn export(&self) -> Value {
        self.read_every_page();
        self.ask("export_statements", &json!({}))
    }
}
