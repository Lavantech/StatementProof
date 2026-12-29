use std::fmt::Display;
use std::future::Future;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use syncengine_local_processor::{Configuration, LocalProcessor, ReviewSettings};
use syncengine_mcp_server::{ServerStopped, serve_assistant};
use syncengine_review_server::{OwnerPassword, ReviewOptions, choose_password, review_router};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;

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
    Mcp(ConfigurationFile),
    #[command(about = "Open the page where you look at statements and resolve open questions")]
    Review(ConfigurationFile),
    #[command(about = "Choose the password of the review page")]
    Password(ConfigurationFile),
}

#[derive(Args)]
struct ConfigurationFile {
    #[arg(long, help = "Full path of the configuration file")]
    config: PathBuf,
}

fn main() -> ExitCode {
    let result = match Arguments::parse().command {
        Command::Mcp(file) => wait_for(serve_mcp(&file.config)),
        Command::Review(file) => wait_for(serve_review(&file.config)),
        Command::Password(file) => ask_for_password(&file.config),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("syncengine: {problem}");
            ExitCode::FAILURE
        }
    }
}

fn wait_for(work: impl Future<Output = Result<(), String>>) -> Result<(), String> {
    Runtime::new().map_err(describe)?.block_on(work)
}

async fn serve_mcp(config: &Path) -> Result<(), String> {
    let processor = open_processor(&read_configuration(config)?)?;
    serve_assistant(processor, tokio::io::stdin(), tokio::io::stdout())
        .await
        .map_err(|ServerStopped| "the connection to the assistant failed".to_owned())
}

async fn serve_review(config: &Path) -> Result<(), String> {
    let configuration = read_configuration(config)?;
    let ReviewSettings {
        password_file,
        port,
    } = review_settings(&configuration)?;
    let password = OwnerPassword::read(password_file).map_err(describe)?;
    let router = review_router(
        open_processor(&configuration)?,
        password,
        ReviewOptions::default(),
    );
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, *port))
        .await
        .map_err(|_| format!("port {port} is in use. Set another one under [review]"))?;
    let address = listener.local_addr().map_err(describe)?;
    eprintln!("syncengine: the review page is open at http://{address}. Press Ctrl+C to stop.");
    axum::serve(listener, router).await.map_err(describe)
}

fn ask_for_password(config: &Path) -> Result<(), String> {
    let configuration = read_configuration(config)?;
    let file = &review_settings(&configuration)?.password_file;
    choose_password(file, |question| rpassword::prompt_password(question)).map_err(describe)?;
    eprintln!("syncengine: the password is saved. Restart the review page if it is open.");
    Ok(())
}

fn read_configuration(config: &Path) -> Result<Configuration, String> {
    Configuration::read(config).map_err(describe)
}

fn open_processor(configuration: &Configuration) -> Result<LocalProcessor, String> {
    LocalProcessor::open(configuration).map_err(describe)
}

fn review_settings(configuration: &Configuration) -> Result<&ReviewSettings, String> {
    configuration
        .review
        .as_ref()
        .ok_or_else(|| "the configuration has no [review] table with a password_file".to_owned())
}

fn describe(problem: impl Display) -> String {
    problem.to_string()
}
