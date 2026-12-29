use rmcp::model::{CallToolRequestParams, Tool};
use rmcp::service::RunningService;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};
use statementproof_local_processor::{Configuration, LocalProcessor};
use statementproof_mcp_server::{ServerStopped, serve_assistant};
use tokio::io::{duplex, split};
use tokio::task::JoinHandle;

const BUFFER: usize = 64 * 1024;

pub(crate) struct Assistant {
    client: RunningService<RoleClient, ()>,
    server: JoinHandle<Result<(), ServerStopped>>,
}

impl Assistant {
    pub(crate) async fn connect(configuration: &str) -> Self {
        let configuration = Configuration::parse(configuration).unwrap();
        let processor = LocalProcessor::open(&configuration).unwrap();
        let (assistant_end, server_end) = duplex(BUFFER);
        let (requests, responses) = split(server_end);
        let server = tokio::spawn(serve_assistant(processor, requests, responses));
        Self {
            client: ().serve(assistant_end).await.unwrap(),
            server,
        }
    }

    pub(crate) async fn tools(&self) -> Vec<Tool> {
        self.client.list_all_tools().await.unwrap()
    }

    pub(crate) fn introduction(&self) -> Value {
        serde_json::to_value(self.client.peer_info().unwrap()).unwrap()
    }

    pub(crate) async fn call(&self, tool: &str, arguments: Value) -> Value {
        let request = CallToolRequestParams::new(tool.to_owned())
            .with_arguments(arguments.as_object().unwrap().clone());
        serde_json::to_value(self.client.call_tool(request).await.unwrap()).unwrap()
    }

    pub(crate) async fn ask(&self, tool: &str, arguments: Value) -> Value {
        let result = self.call(tool, arguments).await;
        assert_eq!(result["isError"], false, "{result}");
        result["structuredContent"].clone()
    }

    pub(crate) async fn refusal(&self, tool: &str, arguments: Value) -> Value {
        let result = self.call(tool, arguments).await;
        assert_eq!(result["isError"], true, "{result}");
        result["structuredContent"].clone()
    }

    pub(crate) async fn finish_job(&self) -> Value {
        loop {
            let status = self.ask("get_status", json!({})).await;
            if status["state"] != "running" {
                return status;
            }
            tokio::task::yield_now().await;
        }
    }

    pub(crate) async fn leave(self) -> Result<(), ServerStopped> {
        self.client.cancel().await.unwrap();
        self.server.await.unwrap()
    }
}
