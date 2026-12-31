use std::fs;
use std::path::{Path, PathBuf};

use statementproof_local_processor::{FirstWorkspace, first_configuration};
use statementproof_model_measurement::{MADE_UP_STATEMENTS, MadeUpStatement, Measurement};
use tempfile::TempDir;

use crate::settings::{describe, open_processor, read_configuration};

const NAME: &str = "practice";
const NOT_MEASURED: &str = "the made-up statements could not be processed";

pub(crate) struct PracticeWorkspace {
    root: TempDir,
}

impl PracticeWorkspace {
    pub(crate) fn create() -> Result<Self, String> {
        let workspace = Self {
            root: tempfile::tempdir().map_err(describe)?,
        };
        let [statements, outbox, state] =
            ["statements", "outbox", "state"].map(|name| workspace.folder().join(name));
        for folder in [&statements, &outbox, &state] {
            fs::create_dir(folder).map_err(describe)?;
        }
        for statement in MADE_UP_STATEMENTS {
            fs::write(statements.join(file_name(statement)), statement.pdf()).map_err(describe)?;
        }
        let configuration = first_configuration(FirstWorkspace {
            name: NAME,
            statements: &statements,
            outbox: &outbox,
            state: &state,
        });
        let configuration = configuration.map_err(describe)?;
        fs::write(workspace.config(), configuration).map_err(describe)?;
        Ok(workspace)
    }

    pub(crate) fn folder(&self) -> &Path {
        self.root.path()
    }

    pub(crate) fn config(&self) -> PathBuf {
        self.folder().join("statementproof.toml")
    }

    pub(crate) fn measure(&self) -> Result<Vec<Measurement>, String> {
        let processor = open_processor(&read_configuration(&self.config())?)?;
        let workspace = processor.workspaces().get(NAME).ok_or(NOT_MEASURED)?;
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
