use std::io;
use std::path::{Path, PathBuf};

use statementproof_application::StoreProblem;
use statementproof_statement_files::{OutboxFolder, PlannedFolder, UnusableFolder, plan_folder};

use crate::{FolderProblem, LocalWorkspace};

const USUAL_EXPORT_FOLDER: &str = "~/StatementProof/exports";

impl LocalWorkspace {
    pub fn export_folder(&self) -> Result<Option<PathBuf>, StoreProblem> {
        match &self.configuration().outbox {
            Some(outbox) => Ok(Some(outbox.clone())),
            None => self.store.export_folder(),
        }
    }

    pub fn suggested_export_folder(&self) -> Result<PathBuf, StoreProblem> {
        let chosen = self.export_folder()?;
        Ok(chosen.unwrap_or_else(|| USUAL_EXPORT_FOLDER.into()))
    }

    pub fn plan_export_folder(&self, folder: &Path) -> Result<PlannedFolder, FolderProblem> {
        let planned = plan_folder(folder)?;
        if self.may_use(&planned.real_path) {
            Ok(planned)
        } else {
            Err(FolderProblem::InTheWay)
        }
    }

    pub fn save_exports_in(&self, folder: &PlannedFolder) -> Result<(), FolderProblem> {
        OutboxFolder::create(&folder.real_path).map_err(|_| UnusableFolder::Unwritable)?;
        Ok(self.store.choose_export_folder(&folder.real_path)?)
    }

    pub fn saves_exports_in(&self, folder: &PlannedFolder) -> Result<bool, StoreProblem> {
        Ok(self.export_folder()?.as_ref() == Some(&folder.real_path) && self.has_outbox()?)
    }

    pub fn has_outbox(&self) -> Result<bool, StoreProblem> {
        Ok(self.outbox()?.is_some())
    }

    pub(crate) fn outbox(&self) -> Result<Option<OutboxFolder>, StoreProblem> {
        if let Some(outbox) = self.folders.outbox() {
            return Ok(Some(outbox.clone()));
        }
        let chosen = self.store.export_folder()?;
        Ok(chosen.and_then(|folder| open_or_create_again(&folder).ok()))
    }
}

fn open_or_create_again(chosen: &Path) -> io::Result<OutboxFolder> {
    match plan_folder(chosen) {
        Ok(planned) if planned.real_path == chosen && !planned.exists => {
            OutboxFolder::create(chosen)
        }
        _ => OutboxFolder::open(chosen),
    }
}
