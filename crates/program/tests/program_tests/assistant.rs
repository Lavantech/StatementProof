use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{RoleClient, ServiceExt};
use serde_json::Value;

use crate::program::{Configured, PROGRAM};

pub(crate) async fn ask(assistant: &RunningService<RoleClient, ()>, tool: &'static str) -> Value {
    let answer = assistant.call_tool(CallToolRequestParams::new(tool)).await;
    answer.unwrap().structured_content.unwrap()
}

pub(crate) async fn process(assistant: &RunningService<RoleClient, ()>) -> Value {
    ask(assistant, "process_statements").await;
    loop {
        let status = ask(assistant, "get_status").await;
        if status["state"] != "running" {
            return status;
        }
    }
}

pub(crate) async fn connect(configured: &Configured) -> RunningService<RoleClient, ()> {
    let mut command = tokio::process::Command::new(PROGRAM);
    command.arg("mcp").arg("--config").arg(&configured.path);
    ().serve(TokioChildProcess::new(command).unwrap())
        .await
        .unwrap()
}
