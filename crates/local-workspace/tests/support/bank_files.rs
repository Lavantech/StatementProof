use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::synthetic_statement::pdf_of;

pub(crate) struct BankFiles {
    root: TempDir,
}

impl BankFiles {
    pub(crate) fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for folder in ["statements", "outbox", "state"] {
            fs::create_dir(root.path().join(folder)).unwrap();
        }
        Self { root }
    }

    pub(crate) fn folder(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    pub(crate) fn settings(&self, more: &str) -> String {
        let statements = self.folder("statements");
        format!(
            "statements = [{statements:?}]\n{}",
            self.without_statements(more)
        )
    }

    pub(crate) fn without_statements(&self, more: &str) -> String {
        format!(
            "outbox = {:?}\nstate = {:?}\n{more}\n",
            self.folder("outbox"),
            self.folder("state"),
        )
    }

    pub(crate) fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        fs::write(self.folder("statements").join(name), content).unwrap();
    }

    pub(crate) fn add_month(&self, month: usize) {
        let name = format!("synthetic-card-1234-{month}.pdf");
        self.write(&name, pdf_of(month));
    }
}
