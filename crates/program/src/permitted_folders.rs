use std::fs::canonicalize;
use std::io::{self, Write};
use std::path::{Path, PathBuf, absolute};

use clap::Args;
use statementproof_local_workspace::LocalWorkspace;

use crate::ConfigurationFile;
use crate::export_folder::describe_export_folder;
use crate::settings::{describe, open_workspace};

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
    let workspace = open_workspace(wanted.file.config.as_deref())?;
    if let Some(folder) = &wanted.forget {
        forget(&workspace, folder)?;
    }
    let folders = workspace.permissions().map_err(|_| DATABASE_PROBLEM)?;
    let mut output = io::stdout();
    if folders.is_empty() {
        writeln!(output, "{NONE}").map_err(describe)?;
    }
    for folder in folders {
        writeln!(output, "{}", folder.display()).map_err(describe)?;
    }
    writeln!(output, "\n{}", describe_export_folder(&workspace)?).map_err(describe)
}

fn forget(workspace: &LocalWorkspace, folder: &Path) -> Result<(), String> {
    let real_path = canonicalize(folder).or_else(|_| absolute(folder));
    let real_path = real_path.map_err(describe)?;
    let is_forgotten = workspace.take_back_permission(&real_path);
    is_forgotten
        .map_err(|_| DATABASE_PROBLEM)?
        .then_some(())
        .ok_or_else(|| format!("there is no permission for {}", real_path.display()))
}
