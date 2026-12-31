use std::fs::canonicalize;
use std::io::{self, Write};
use std::path::{Path, PathBuf, absolute};

use clap::Args;
use statementproof_local_processor::LocalProcessor;

use crate::ConfigurationFile;
use crate::settings::{describe, open_processor, read_configuration};

const NONE: &str = "You have not permitted a folder in a conversation yet.";
const DATABASE_PROBLEM: &str = "the permissions in the database cannot be used";

#[derive(Args)]
pub(crate) struct WantedFolders {
    #[arg(
        long,
        value_name = "FOLDER",
        help = "Take back the permission for this folder"
    )]
    forget: Option<PathBuf>,
    #[command(flatten)]
    file: ConfigurationFile,
}

pub(crate) fn show_folders(wanted: &WantedFolders) -> Result<(), String> {
    let configuration = read_configuration(wanted.file.config.as_deref())?;
    let processor = open_processor(&configuration)?;
    if let Some(folder) = &wanted.forget {
        forget(&processor, folder)?;
    }
    let mut lines = Vec::new();
    for (name, workspace) in processor.workspaces() {
        let folders = workspace.permissions().map_err(|_| DATABASE_PROBLEM)?;
        let folders = folders.iter().map(|folder| folder.display());
        lines.extend(folders.map(|folder| format!("{name}: {folder}")));
    }
    if lines.is_empty() {
        lines.push(NONE.to_owned());
    }
    writeln!(io::stdout(), "{}", lines.join("\n")).map_err(describe)
}

fn forget(processor: &LocalProcessor, folder: &Path) -> Result<(), String> {
    let real_path = canonicalize(folder).or_else(|_| absolute(folder));
    let real_path = real_path.map_err(describe)?;
    let mut is_forgotten = false;
    for workspace in processor.workspaces().values() {
        let forgotten = workspace.take_back_permission(&real_path);
        is_forgotten |= forgotten.map_err(|_| DATABASE_PROBLEM)?;
    }
    is_forgotten
        .then_some(())
        .ok_or_else(|| format!("there is no permission for {}", real_path.display()))
}
