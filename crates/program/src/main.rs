mod serving;
mod settings;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use statementproof_local_processor::hide_panic_messages;
use statementproof_mcp_server::make_assistant_key;
use statementproof_review_server::choose_password;
use tokio::runtime::Runtime;

use crate::serving::{serve_home, serve_mcp, serve_review};
use crate::settings::{describe, read_configuration, review_settings, server_settings};

#[derive(Parser)]
#[command(
    name = "statementproof",
    version,
    about = "Turns bank statements into verified OFX files"
)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Serve an AI assistant over standard input and output")]
    Mcp(ConfigurationFile),
    #[command(about = "Open the page where you look at statements and resolve open questions")]
    Review(ConfigurationFile),
    #[command(about = "Serve the review page and an AI assistant to your other devices")]
    Serve(ConfigurationFile),
    #[command(about = "Choose the password of the review page")]
    Password(ConfigurationFile),
    #[command(about = "Make the key an AI assistant needs to connect from another device")]
    AssistantKey(ConfigurationFile),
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

fn main() -> ExitCode {
    hide_panic_messages();
    let result = match Arguments::parse().command {
        Command::Mcp(file) => wait_for(serve_mcp(&file.config)),
        Command::Review(file) => wait_for(serve_review(&file.config)),
        Command::Serve(file) => wait_for(serve_home(&file.config)),
        Command::Password(file) => ask_for_password(&file.config),
        Command::AssistantKey(file) => show_new_key(&file.config),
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

fn ask_for_password(config: &Path) -> Result<(), String> {
    let configuration = read_configuration(config)?;
    let file = &review_settings(&configuration)?.password_file;
    choose_password(file, |question| rpassword::prompt_password(question)).map_err(describe)?;
    eprintln!("statementproof: the password is saved. Restart the review page if it is open.");
    Ok(())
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
