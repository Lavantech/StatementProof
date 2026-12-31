mod assistants;
mod default_places;
mod export_folder;
mod measurement_report;
mod measuring;
mod open_folders;
mod permitted_folders;
mod practice_workspace;
mod server_command;
mod serving;
mod settings;
mod setup;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, value_parser};
use statementproof_local_workspace::hide_panic_messages;
use statementproof_mcp_server::make_assistant_key;
use tokio::runtime::Runtime;

use crate::measuring::measure_model;
use crate::permitted_folders::{WantedFolders, show_folders};
use crate::serving::{serve_home, serve_mcp};
use crate::settings::{describe, read_configuration, server_settings};
use crate::setup::{WantedSetup, set_up};

#[derive(Parser)]
#[command(
    name = "statementproof",
    version,
    about = "Turns bank statements into verified files for your budget program"
)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Connect the AI assistants on this computer")]
    Setup(WantedSetup),
    #[command(about = "Serve an AI assistant over standard input and output")]
    Mcp(ConfigurationFile),
    #[command(about = "Show your folders, or take a permission back")]
    Folders(WantedFolders),
    #[command(about = "Serve AI assistants on your other devices")]
    Serve(ConfigurationFile),
    #[command(about = "Make the key an AI assistant needs to connect from another device")]
    AssistantKey(ConfigurationFile),
    #[command(about = "Let a model in Claude Code read made-up statements and count its mistakes")]
    MeasureModel(ModelToMeasure),
}

#[derive(Args)]
struct ConfigurationFile {
    #[arg(
        long,
        env = "STATEMENTPROOF_CONFIG",
        help = "Your configuration file, if it is not at the usual place"
    )]
    config: Option<PathBuf>,
}

#[derive(Args)]
struct ModelToMeasure {
    #[arg(help = "The model as Claude Code calls it, such as opus or sonnet")]
    model: String,
    #[arg(
        long,
        default_value_t = 3,
        value_parser = value_parser!(u8).range(1..),
        help = "How many times the model reads every statement"
    )]
    times: u8,
}

fn main() -> ExitCode {
    hide_panic_messages();
    match run(Arguments::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("statementproof: {problem}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Setup(wanted) => set_up(&wanted),
        Command::Mcp(file) => wait_for(serve_mcp(file.config.as_deref())),
        Command::Folders(wanted) => show_folders(&wanted),
        Command::Serve(file) => wait_for(serve_home(file.config.as_deref())),
        Command::AssistantKey(file) => show_new_key(file.config.as_deref()),
        Command::MeasureModel(wanted) => measure_model(&wanted.model, wanted.times),
    }
}

fn wait_for(work: impl Future<Output = Result<(), String>>) -> Result<(), String> {
    Runtime::new().map_err(describe)?.block_on(work)
}

fn show_new_key(config: Option<&Path>) -> Result<(), String> {
    let configuration = read_configuration(config)?;
    let file = &server_settings(&configuration)?.assistant_key_file;
    let key = make_assistant_key(file).map_err(describe)?;
    writeln!(io::stdout(), "{key}").map_err(describe)?;
    eprintln!(
        "statementproof: this key is shown only once. An earlier key stops working \
        when you restart the server."
    );
    Ok(())
}
