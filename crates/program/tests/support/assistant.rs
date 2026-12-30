use std::path::Path;
use std::time::{Duration, Instant};

use rmcp::model::CallToolRequestParams;
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{RoleClient, ServiceExt};
use serde_json::Value;
use tokio::process::Command;

const LONGEST_JOB: Duration = Duration::from_secs(60);

pub(crate) async fn ask(assistant: &RunningService<RoleClient, ()>, tool: &'static str) -> Value {
    let answer = assistant.call_tool(CallToolRequestParams::new(tool)).await;
    answer.unwrap().structured_content.unwrap()
}

pub(crate) async fn process(assistant: &RunningService<RoleClient, ()>) -> Value {
    ask(assistant, "process_statements").await;
    finish_job(assistant).await
}

pub(crate) async fn finish_job(assistant: &RunningService<RoleClient, ()>) -> Value {
    let started = Instant::now();
    while started.elapsed() < LONGEST_JOB {
        let status = ask(assistant, "get_status").await;
        if status["state"] != "running" {
            return status;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("the job never finished");
}

pub(crate) async fn connect(configuration: &Path) -> RunningService<RoleClient, ()> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_statementproof"));
    command.arg("mcp").arg("--config").arg(configuration);
    start(command).await
}

pub(crate) async fn start(command: Command) -> RunningService<RoleClient, ()> {
    ().serve(TokioChildProcess::new(command).unwrap())
        .await
        .unwrap()
}
