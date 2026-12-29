use std::fmt::Display;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use syncengine_local_processor::{Configuration, LocalProcessor};
use syncengine_mcp_server::{ServerStopped, serve_assistant};

#[derive(Parser)]
#[command(
    name = "syncengine",
    about = "Turns bank statements into verified OFX files"
)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Serve an AI assistant over standard input and output")]
    Mcp {
        #[arg(long, help = "Full path of the configuration file")]
        config: PathBuf,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let Command::Mcp { config } = Arguments::parse().command;
    match serve_mcp(config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("syncengine: {problem}");
            ExitCode::FAILURE
        }
    }
}

async fn serve_mcp(config: PathBuf) -> Result<(), String> {
    let configuration = Configuration::read(&config).map_err(describe)?;
    let processor = LocalProcessor::open(&configuration).map_err(describe)?;
    serve_assistant(processor, tokio::io::stdin(), tokio::io::stdout())
        .await
        .map_err(|ServerStopped| "the connection to the assistant failed".to_owned())
}

fn describe(problem: impl Display) -> String {
    problem.to_string()
}
