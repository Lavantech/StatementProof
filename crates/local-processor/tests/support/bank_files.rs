use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::synthetic_statement::{csv_of, pdf_of};

pub(crate) struct BankFiles {
    root: TempDir,
}

impl BankFiles {
    pub(crate) fn new(workspaces: &[&str]) -> Self {
        let root = tempfile::tempdir().unwrap();
        for workspace in workspaces {
            for folder in ["statements", "outbox", "state"] {
                fs::create_dir_all(root.path().join(workspace).join(folder)).unwrap();
            }
        }
        Self { root }
    }

    pub(crate) fn folder(&self, workspace: &str, folder: &str) -> PathBuf {
        self.root.path().join(workspace).join(folder)
    }

    pub(crate) fn settings(&self, workspace: &str, more: &str) -> String {
        format!(
            "[workspaces.{workspace}]\nstatements = [{:?}]\noutbox = {:?}\nstate = {:?}\n{more}\n",
            self.folder(workspace, "statements"),
            self.folder(workspace, "outbox"),
            self.folder(workspace, "state"),
        )
    }

    pub(crate) fn write(&self, workspace: &str, name: &str, content: impl AsRef<[u8]>) {
        fs::write(self.folder(workspace, "statements").join(name), content).unwrap();
    }

    pub(crate) fn add_month(&self, workspace: &str, month: usize) {
        let name = format!("synthetic-card-1234-{month}");
        self.write(workspace, &format!("{name}.csv"), csv_of(month));
        self.write(workspace, &format!("{name}.pdf"), pdf_of(month));
    }
}
