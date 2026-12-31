use std::fs;
use std::path::{Path, PathBuf};

use statementproof_made_up_statements::{MADE_UP_STATEMENTS, MadeUpStatement, Measurement};
use tempfile::TempDir;
use toml_edit::{Array, DocumentMut, value};

use crate::server_command::text_of;
use crate::settings::{describe, open_workspace};

const STATEMENTS: &str = "statements";
const NOT_MEASURED: &str = "the made-up statements could not be processed";

pub(crate) struct PracticeWorkspace {
    root: TempDir,
}

impl PracticeWorkspace {
    pub(crate) fn create() -> Result<Self, String> {
        let workspace = Self {
            root: tempfile::tempdir().map_err(describe)?,
        };
        let create = |name| {
            let folder = workspace.folder().join(name);
            fs::create_dir(&folder).map_err(describe)?;
            text_of(&folder)
        };
        let mut configuration = DocumentMut::new();
        let statements = Array::from_iter([create(STATEMENTS)?]);
        configuration.insert(STATEMENTS, value(statements));
        for name in ["outbox", "state"] {
            configuration.insert(name, value(create(name)?));
        }
        fs::write(workspace.config(), configuration.to_string()).map_err(describe)?;
        for statement in MADE_UP_STATEMENTS {
            let file = workspace
                .folder()
                .join(STATEMENTS)
                .join(file_name(statement));
            fs::write(file, statement.pdf()).map_err(describe)?;
        }
        Ok(workspace)
    }

    pub(crate) fn folder(&self) -> &Path {
        self.root.path()
    }

    pub(crate) fn config(&self) -> PathBuf {
        self.folder().join("statementproof.toml")
    }

    pub(crate) fn measure(&self) -> Result<Vec<Measurement>, String> {
        let workspace = open_workspace(Some(&self.config()))?;
        let review = workspace.review().map_err(|_| NOT_MEASURED)?;
        let measurements = MADE_UP_STATEMENTS.iter().map(|statement| {
            let name = file_name(statement);
            let item = review
                .items
                .iter()
                .find(|item| item.pdf.file.path() == Path::new(&name));
            let item = item.ok_or(NOT_MEASURED)?;
            let reading = workspace
                .reading_of(&item.pdf.fingerprint)
                .map_err(|_| NOT_MEASURED)?;
            Ok(Measurement::of(
                statement,
                &reading,
                &item.assessment.result,
            ))
        });
        measurements.collect()
    }
}

fn file_name(statement: &MadeUpStatement) -> String {
    format!("{}.pdf", statement.name)
}
