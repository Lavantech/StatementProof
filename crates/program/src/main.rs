mod measurement_report;
mod measuring;
mod serving;
mod settings;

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
use crate::settings::{describe, read_configuration, server_settings};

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
        help = "Full path of the configuration file"
    )]
    config: PathBuf,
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
    let result = match Arguments::parse().command {
        Command::Mcp(file) => wait_for(serve_mcp(&file.config)),
        Command::Serve(file) => wait_for(serve_home(&file.config)),
        Command::AssistantKey(file) => show_new_key(&file.config),
        Command::MeasureModel(model) => measure_model(&model.file.config, model.ai, model.times),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("statementproof: {problem}");
            ExitCode::FAILURE
        }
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
