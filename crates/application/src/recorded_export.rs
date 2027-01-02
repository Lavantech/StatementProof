use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use statementproof_domain::private_debug;

use crate::{ExportFormat, RecordedStatement, StatementKey};

#[derive(Clone, PartialEq, Eq)]
pub struct RecordedExport {
    pub format: ExportFormat,
    pub folder: Option<PathBuf>,
    pub file_name: String,
    pub positions: BTreeSet<usize>,
    pub state: FileState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    NotChecked,
    Exists,
    Gone,
}

private_debug!(RecordedExport {
    format,
    positions,
    state
});

pub fn check_exported_files(
    recorded: &mut [RecordedStatement],
    wanted: &BTreeSet<&StatementKey>,
    mut is_gone: impl FnMut(&Path, &str) -> bool,
) {
    for statement in recorded {
        if statement.transactions.is_none() || !wanted.contains(&statement.revision.key) {
            continue;
        }
        for export in &mut statement.exports {
            let folder = export.folder.as_deref();
            let is_gone = folder.is_some_and(|folder| is_gone(folder, &export.file_name));
            export.state = if is_gone {
                FileState::Gone
            } else {
                FileState::Exists
            };
        }
    }
}
