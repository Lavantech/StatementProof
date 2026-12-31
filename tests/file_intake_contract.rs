use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::symlink;

use statementproof_application::{
    EvidenceMemory, FileProblem, StatementIntake, take_in_statements,
};
use statementproof_made_up_statements::draw_pages;
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_statement_files::StatementFolders;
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
        for folder in ["statements", "elsewhere"] {
            fs::create_dir(root.path().join(folder)).unwrap();
        }
        Self { root }
    }

    fn write(&self, path: &str, content: &[u8]) {
        fs::write(self.root.path().join(path), content).unwrap();
    }

    fn take_in(&self) -> StatementIntake {
        let folder = fs::canonicalize(self.root.path().join("statements")).unwrap();
        take_in_statements(
            &StatementFolders::open(&BTreeSet::from([folder]), BTreeSet::new()),
            &PdfStatementReader,
            &EvidenceMemory::default(),
            &BTreeMap::new(),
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
    owner.write("statements/a.pdf", &draw_pages(&[PDF]));
    owner.write("statements/a (1).pdf", &draw_pages(&[PDF]));

    let intake = owner.take_in();

    assert_eq!(names(&intake), ["a (1).pdf"]);
    assert_eq!(intake.duplicates.len(), 1);
}

#[test]
fn a_file_that_is_not_a_pdf_is_counted() {
    let owner = Owner::new();
    owner.write("statements/a.pdf", &draw_pages(&[PDF]));
    owner.write("statements/a.csv", b"Date,Amount\n2026-11-17,84.75\n");

    let intake = owner.take_in();

    assert_eq!(names(&intake), ["a.pdf"]);
    assert_eq!(intake.other_files, 1);
}

#[test]
fn a_link_to_a_statement_elsewhere_is_never_followed() {
    let owner = Owner::new();
    owner.write("elsewhere/a.pdf", &draw_pages(&[PDF]));
    symlink(
        "../elsewhere/a.pdf",
        owner.root.path().join("statements/a.pdf"),
    )
    .unwrap();

    let intake = owner.take_in();

    assert_eq!(names(&intake), [""; 0]);
    assert_eq!(intake.refused[0].problem, FileProblem::OutsideFolder);
}
