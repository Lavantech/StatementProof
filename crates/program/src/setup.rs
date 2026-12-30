use std::fs::DirBuilder;
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf, absolute};

use clap::Args;
use statementproof_local_processor::{
    Configuration, FirstWorkspace, create_private_file, first_configuration,
};

use crate::assistant_settings::{ClaudeCode, ServerCommand};
use crate::chosen_model::{WantedModel, missing_models};
use crate::default_places::{DefaultPlaces, FIRST_WORKSPACE};
use crate::open_folders;
use crate::settings::{describe, open_processor, read_configuration};

const OWNER_ONLY: u32 = 0o700;

#[derive(Args)]
pub(crate) struct WantedSetup {
    #[arg(
        long,
        env = "STATEMENTPROOF_CONFIG",
        help = "Where to write the configuration file"
    )]
    config: Option<PathBuf>,
    #[arg(long, help = "Folder for your PDF statements")]
    statements: Option<PathBuf>,
    #[arg(long, help = "Folder for the exported files")]
    exports: Option<PathBuf>,
    #[arg(long, help = "Folder for the database")]
    state: Option<PathBuf>,
    #[command(flatten)]
    model: WantedModel,
    #[arg(long, help = "Leave the settings of Claude Code as they are")]
    skip_claude_code: bool,
}

pub(crate) fn set_up(wanted: &WantedSetup) -> Result<(), String> {
    let places = DefaultPlaces::find()?;
    let is_elsewhere = wanted.config.is_some();
    let config = place(wanted.config.as_ref(), &places.config)?;
    let model = wanted.model.settings()?;
    let mut output = io::stdout();
    let configuration = if config.exists() {
        wanted.refuse_folders_for(&config)?;
        if model.is_some() {
            return Err(already_exists(&config, "AI model"));
        }
        let configuration = read_configuration(&config)?;
        open_processor(&configuration)?;
        writeln!(output, "Kept {}", config.display()).map_err(describe)?;
        configuration
    } else {
        let statements = place(wanted.statements.as_ref(), &places.statements)?;
        let exports = place(wanted.exports.as_ref(), &places.exports)?;
        let state = place(wanted.state.as_ref(), &places.state)?;
        let configuration = create_first_workspace(
            &config,
            FirstWorkspace {
                name: FIRST_WORKSPACE,
                statements: &statements,
                outbox: &exports,
                state: &state,
                model: model.as_ref(),
            },
        )?;
        writeln!(
            output,
            "Created {}\n\nPut your statements into  {}\nExports appear in         {}",
            config.display(),
            statements.display(),
            exports.display()
        )
        .map_err(describe)?;
        configuration
    };
    let warnings = open_folders::warnings(&configuration).map_err(describe)?;
    for warning in warnings.into_iter().chain(missing_models(&configuration)) {
        writeln!(output, "\n{warning}").map_err(describe)?;
    }
    let command = ServerCommand::new(is_elsewhere.then_some(config.as_path()))?;
    if !wanted.skip_claude_code {
        let result = explain(&command.connect_claude_code());
        writeln!(output, "\n{result}").map_err(describe)?;
    }
    writeln!(
        output,
        "\nAnother assistant needs this in its MCP settings:\n\n{}",
        command.settings()
    )
    .map_err(describe)
}

impl WantedSetup {
    fn refuse_folders_for(&self, config: &Path) -> Result<(), String> {
        let folders = [&self.statements, &self.exports, &self.state];
        if folders.into_iter().any(Option::is_some) {
            return Err(already_exists(config, "folders"));
        }
        Ok(())
    }
}

fn already_exists(config: &Path, unchanged: &str) -> String {
    let config = config.display();
    format!("{config} already exists. Change the {unchanged} in that file")
}

fn create_first_workspace(
    config: &Path,
    workspace: FirstWorkspace<'_>,
) -> Result<Configuration, String> {
    let text = first_configuration(workspace).map_err(describe)?;
    let configuration = Configuration::parse(&text).map_err(describe)?;
    for folder in [workspace.statements, workspace.outbox, workspace.state] {
        create_folder(folder)?;
    }
    open_processor(&configuration)?;
    if let Some(folder) = config.parent() {
        create_folder(folder)?;
    }
    create_private_file(config, &text)
        .map_err(|error| format!("cannot write {}: {error}", config.display()))?;
    Ok(configuration)
}

fn create_folder(folder: &Path) -> Result<(), String> {
    DirBuilder::new()
        .recursive(true)
        .mode(OWNER_ONLY)
        .create(folder)
        .map_err(|error| format!("cannot create the folder {}: {error}", folder.display()))
}

fn place(wanted: Option<&PathBuf>, usual: &Path) -> Result<PathBuf, String> {
    absolute(wanted.map_or(usual, PathBuf::as_path)).map_err(describe)
}

fn explain(claude_code: &ClaudeCode) -> String {
    match claude_code {
        ClaudeCode::Connected => {
            "Connected Claude Code. Start a new conversation and say: Export my new statements."
                .to_owned()
        }
        ClaudeCode::NotInstalled => "Claude Code is not installed.".to_owned(),
        ClaudeCode::NotChanged(reason) => format!("Claude Code was not changed: {reason}"),
    }
}
