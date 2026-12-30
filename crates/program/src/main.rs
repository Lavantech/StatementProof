mod assistant_settings;
mod chosen_model;
mod default_places;
mod measurement_report;
mod measuring;
mod open_folders;
mod serving;
mod settings;
mod setup;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Args, Parser, Subcommand, value_parser};
use statementproof_local_processor::{AiChoice, hide_panic_messages};
use statementproof_mcp_server::make_assistant_key;
use strum::VariantNames;
use tokio::runtime::Runtime;

use crate::measuring::measure_model;
use crate::serving::{serve_home, serve_mcp};
use crate::settings::{describe, find_configuration, read_configuration, server_settings};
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
    #[command(about = "Create the folders and the configuration, and connect Claude Code")]
    Setup(WantedSetup),
    #[command(about = "Serve an AI assistant over standard input and output")]
    Mcp(ConfigurationFile),
    #[command(about = "Serve AI assistants on your other devices")]
    Serve(ConfigurationFile),
    #[command(about = "Make the key an AI assistant needs to connect from another device")]
    AssistantKey(ConfigurationFile),
    #[command(about = "Measure how well an AI model reads made-up statements")]
    MeasureModel(ModelToMeasure),
}

#[derive(Args)]
struct ConfigurationFile {
    #[arg(
        long,
        env = "STATEMENTPROOF_CONFIG",
        help = "The configuration file, if it is not the one setup created"
    )]
    config: Option<PathBuf>,
}

impl ConfigurationFile {
    fn find(self) -> Result<PathBuf, String> {
        find_configuration(self.config)
    }
}

#[derive(Args)]
struct ModelToMeasure {
    #[command(flatten)]
    file: ConfigurationFile,
    #[arg(
        long,
        value_parser = PossibleValuesParser::new(AiChoice::VARIANTS)
            .try_map(|choice| choice.parse::<AiChoice>()),
        help = "The model to ask, as in the ai setting of a workspace"
    )]
    ai: AiChoice,
    #[arg(
        long,
        default_value_t = 3,
        value_parser = value_parser!(u8).range(1..),
        help = "How many times to ask about every statement"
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
        Command::Mcp(file) => wait_for(serve_mcp(&file.find()?)),
        Command::Serve(file) => wait_for(serve_home(&file.find()?)),
        Command::AssistantKey(file) => show_new_key(&file.find()?),
        Command::MeasureModel(model) => measure_model(&model.file.find()?, model.ai, model.times),
    }
}

fn wait_for(work: impl Future<Output = Result<(), String>>) -> Result<(), String> {
    Runtime::new().map_err(describe)?.block_on(work)
}

fn show_new_key(config: &Path) -> Result<(), String> {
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
