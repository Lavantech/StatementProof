use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;

use statementproof_application::{
    EvidenceMemory, FileProblem, StatementIntake, take_in_statements,
};
use statementproof_pdf_drawing::draw_pages;
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_statement_files::{DeclaredFolders, StatementFolders, Workspaces};
use tempfile::TempDir;

const PDF: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$100.00|$184.75|$10.00
Trans date|Post date|Description|Amount (CAD)
Nov 16|Nov 17|SYNTHETIC GROCER|$84.75";

struct Owner {
    root: TempDir,
}

impl Owner {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for name in ["personal", "business"] {
            for folder in [
                name.to_owned(),
                format!("{name}-outbox"),
                format!("{name}-state"),
            ] {
                fs::create_dir(root.path().join(folder)).unwrap();
            }
        }
        Self { root }
    }

    fn write(&self, path: &str, content: &[u8]) {
        fs::write(self.root.path().join(path), content).unwrap();
    }

    fn take_in(&self, workspace: &str) -> StatementIntake {
        let folders = |name: &str| {
            let declared = DeclaredFolders {
                statements: vec![self.root.path().join(name)],
                outbox: self.root.path().join(format!("{name}-outbox")),
                state: self.root.path().join(format!("{name}-state")),
            };
            (name.to_owned(), declared)
        };
        let declared = BTreeMap::from([folders("personal"), folders("business")]);
        let workspaces = Workspaces::open(&declared).unwrap();
        take_in_statements(
            &StatementFolders::open(workspaces.get(workspace).unwrap().statements()),
            &PdfStatementReader,
            &EvidenceMemory::default(),
        )
        .unwrap()
    }
}

fn names(intake: &StatementIntake) -> Vec<&str> {
    let files = intake.statements.iter().map(|statement| &statement.file);
    files.map(|file| file.path().to_str().unwrap()).collect()
}

#[test]
fn an_exact_copy_is_set_aside() {
    let owner = Owner::new();
    owner.write("personal/a.pdf", &draw_pages(&[PDF]));
    owner.write("personal/a (1).pdf", &draw_pages(&[PDF]));

    let intake = owner.take_in("personal");

    assert_eq!(names(&intake), ["a (1).pdf"]);
    assert_eq!(intake.duplicates.len(), 1);
}

#[test]
fn a_file_that_is_not_a_pdf_is_counted() {
    let owner = Owner::new();
    owner.write("personal/a.pdf", &draw_pages(&[PDF]));
    owner.write("personal/a.csv", b"Date,Amount\n2026-11-17,84.75\n");

    let intake = owner.take_in("personal");

    assert_eq!(names(&intake), ["a.pdf"]);
    assert_eq!(intake.other_files, 1);
}

#[test]
fn a_statement_of_another_workspace_is_never_read() {
    let owner = Owner::new();
    owner.write("business/a.pdf", &draw_pages(&[PDF]));
    symlink(
        "../business/a.pdf",
        owner.root.path().join("personal/a.pdf"),
    )
    .unwrap();

    let intake = owner.take_in("personal");

    assert_eq!(names(&intake), [""; 0]);
    assert_eq!(intake.refused[0].problem, FileProblem::OutsideFolder);
    assert_eq!(names(&owner.take_in("business")), ["a.pdf"]);
}
