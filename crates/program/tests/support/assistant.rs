use std::path::Path;

use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Map, Value};
use tokio::process::Command;

pub(crate) type Assistant = RunningService<RoleClient, ()>;

pub(crate) async fn ask(assistant: &Assistant, tool: &'static str) -> Value {
    ask_with(assistant, tool, Map::new()).await
}

pub(crate) async fn ask_with(
    assistant: &Assistant,
    tool: &'static str,
    arguments: Map<String, Value>,
) -> Value {
    let request = CallToolRequestParams::new(tool).with_arguments(arguments);
    let answer = assistant.call_tool(request).await;
    answer.unwrap().structured_content.unwrap()
}

pub(crate) async fn connect(configuration: &Path) -> Assistant {
    let mut command = Command::new(env!("CARGO_BIN_EXE_statementproof"));
    command.arg("mcp").arg("--config").arg(configuration);
    start(command).await
}

pub(crate) async fn start(command: Command) -> Assistant {
    ().serve(TokioChildProcess::new(command).unwrap())
        .await
        .unwrap()
}
