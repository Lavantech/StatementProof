use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use statementproof_application::{
    Document, DuplicateFile, EvidenceMemory, EvidenceProblem, EvidenceReader, FileListing,
    FileProblem, NoEvidence, RefusedFile, StatementEvidence, StatementFile, StatementIntake,
    StatementPdf, StatementSource, TooManyFiles, take_in_statements,
};
use statementproof_domain::{EntryDates, Fingerprint};

use crate::agreeing_statement::{Entry, agreeing_statement, march};
use crate::pdfs::key;

struct InMemoryFiles<'a>(&'a [(&'a str, &'a str)]);

struct FullFolder;

#[derive(Default)]
struct CentsOnlyReader {
    readings: AtomicUsize,
}

fn file(name: &str) -> StatementFile {
    StatementFile::new(PathBuf::from("inbox"), PathBuf::from(name))
}

fn refused(name: &str, problem: FileProblem) -> RefusedFile {
    RefusedFile {
        file: file(name),
        problem,
    }
}

fn fingerprint(text: &str) -> Fingerprint {
    let mut padded = [0; 32];
    padded[..text.len()].copy_from_slice(text.as_bytes());
    Fingerprint::from_sha256(padded)
}

impl StatementSource for InMemoryFiles<'_> {
    fn list(&self) -> Result<FileListing, TooManyFiles> {
        let (outside, inside): (Vec<_>, Vec<_>) =
            self.0.iter().partition(|(_, text)| *text == "outside");
        Ok(FileListing {
            files: inside.into_iter().map(|(name, _)| file(name)).collect(),
            refused: outside
                .into_iter()
                .map(|(name, _)| refused(name, FileProblem::OutsideFolder))
                .collect(),
            other_files: 3,
        })
    }

    fn read(&self, wanted: &StatementFile) -> Result<Document, FileProblem> {
        let (_, text) = self
            .0
            .iter()
            .find(|(name, _)| file(name) == *wanted)
            .unwrap();
        if *text == "locked" {
            return Err(FileProblem::Unreadable);
        }
        Ok(Document {
            fingerprint: fingerprint(text),
            bytes: text.as_bytes().to_vec(),
        })
    }
}

impl StatementSource for FullFolder {
    fn list(&self) -> Result<FileListing, TooManyFiles> {
        Err(TooManyFiles)
    }

    fn read(&self, _: &StatementFile) -> Result<Document, FileProblem> {
        Err(FileProblem::Unreadable)
    }
}

impl EvidenceReader for CentsOnlyReader {
    fn read_evidence(&self, document: &[u8]) -> Result<StatementEvidence, EvidenceProblem> {
        self.readings.fetch_add(1, Ordering::Relaxed);
        match str::from_utf8(document).unwrap() {
            "slow" => Err(EvidenceProblem::TookTooLong),
            "damaged" => Err(EvidenceProblem::Damaged),
            cents => Ok(statement_of(cents.parse().unwrap())),
        }
    }
}

fn statement_of(cents: i64) -> StatementEvidence {
    let entry = Entry {
        id: None,
        dates: EntryDates::Posted(march(3)),
        description: "SYNTHETIC",
        cents,
    };
    agreeing_statement(&[entry]).1
}

fn read(name: &str, cents: &str) -> StatementPdf {
    StatementPdf {
        file: file(name),
        fingerprint: fingerprint(cents),
        evidence: Ok(Arc::new(statement_of(cents.parse().unwrap()))),
    }
}

fn take_in(files: &[(&str, &str)]) -> StatementIntake {
    take_in_statements(
        &InMemoryFiles(files),
        &CentsOnlyReader::default(),
        &EvidenceMemory::default(),
        &BTreeMap::new(),
    )
    .unwrap()
}

#[test]
fn every_pdf_is_read_in_the_order_of_the_names() {
    let intake = take_in(&[("march.pdf", "-1250"), ("april.pdf", "-777")]);

    assert_eq!(
        intake.statements,
        [read("april.pdf", "-777"), read("march.pdf", "-1250")]
    );
    assert_eq!(intake.other_files, 3);
}

#[test]
fn a_pdf_that_cannot_be_read_does_not_stop_the_others() {
    let intake = take_in(&[("a.pdf", "damaged"), ("b.pdf", "-1250")]);

    assert_eq!(
        intake.statements,
        [
            StatementPdf {
                file: file("a.pdf"),
                fingerprint: fingerprint("damaged"),
                evidence: Err(NoEvidence::Problem(EvidenceProblem::Damaged)),
            },
            read("b.pdf", "-1250"),
        ]
    );
}

#[test]
fn exact_copies_are_set_aside() {
    let intake = take_in(&[
        ("statement.pdf", "-1250"),
        ("statement (1).pdf", "-1250"),
        ("other.pdf", "-777"),
    ]);

    assert_eq!(
        intake.statements,
        [
            read("other.pdf", "-777"),
            read("statement (1).pdf", "-1250")
        ]
    );
    assert_eq!(
        intake.duplicates,
        [DuplicateFile {
            file: file("statement.pdf"),
            same_as: file("statement (1).pdf"),
        }]
    );
}

#[test]
fn every_file_that_was_not_opened_is_reported_in_order() {
    let intake = take_in(&[
        ("c.pdf", "outside"),
        ("b.pdf", "locked"),
        ("a.pdf", "outside"),
    ]);

    assert_eq!(intake.statements, []);
    assert_eq!(
        intake.refused,
        [
            refused("a.pdf", FileProblem::OutsideFolder),
            refused("b.pdf", FileProblem::Unreadable),
            refused("c.pdf", FileProblem::OutsideFolder),
        ]
    );
}

#[test]
fn a_folder_with_too_many_files_is_not_read() {
    let taken = take_in_statements(
        &FullFolder,
        &CentsOnlyReader::default(),
        &EvidenceMemory::default(),
        &BTreeMap::new(),
    );

    assert_eq!(taken.unwrap_err(), TooManyFiles);
}

#[test]
fn debug_output_hides_file_names_and_content() {
    let files = [("card-1234.pdf", "-1250"), ("copy.pdf", "-1250")];
    let document = InMemoryFiles(&files).read(&file("copy.pdf")).unwrap();
    let output = format!("{:?} {document:?}", take_in(&files));

    assert!(output.contains("StatementFile"));
    assert!(output.contains("Document"));
    for hidden in ["card", "copy", "inbox", "1250", "SYNTHETIC"] {
        assert!(!output.contains(hidden), "{hidden}");
    }
}

fn read_in_turn(visits: &[&[(&str, &str)]]) -> Vec<(usize, Vec<StatementPdf>)> {
    let reader = CentsOnlyReader::default();
    let already_read = EvidenceMemory::default();
    let visit = |files: &&[(&str, &str)]| {
        let intake = take_in_statements(
            &InMemoryFiles(files),
            &reader,
            &already_read,
            &BTreeMap::new(),
        );
        (
            reader.readings.swap(0, Ordering::Relaxed),
            intake.unwrap().statements,
        )
    };
    visits.iter().map(visit).collect()
}

#[test]
fn a_pdf_is_read_once_while_it_stays_in_the_folder() {
    let march = ("march.pdf", "-1250");
    let damaged = ("damaged.pdf", "damaged");
    let changed_march = ("march.pdf", "-1300");

    let visits = read_in_turn(&[
        &[march, damaged],
        &[damaged, march],
        &[changed_march, damaged],
        &[march],
    ]);

    let readings: Vec<usize> = visits.iter().map(|(readings, _)| *readings).collect();
    assert_eq!(readings, [2, 0, 1, 1]);
    assert_eq!(visits[1].1, visits[0].1);
    assert_ne!(visits[2].1, visits[0].1);
}

#[test]
fn a_recorded_pdf_is_counted_but_never_read_again() {
    let files = [("april.pdf", "-777"), ("march.pdf", "-1250")];
    let reader = CentsOnlyReader::default();
    let recorded = key("1234");

    let intake = take_in_statements(
        &InMemoryFiles(&files),
        &reader,
        &EvidenceMemory::default(),
        &BTreeMap::from([(fingerprint("-1250"), recorded.clone())]),
    )
    .unwrap();

    assert_eq!(reader.readings.into_inner(), 1);
    assert_eq!(
        intake.statements,
        [
            read("april.pdf", "-777"),
            StatementPdf {
                file: file("march.pdf"),
                fingerprint: fingerprint("-1250"),
                evidence: Err(NoEvidence::AlreadyRecorded(recorded.clone())),
            },
        ]
    );
    assert_eq!(intake.recorded(), BTreeSet::from([&recorded]));
}

#[test]
fn a_pdf_that_took_too_long_is_tried_again() {
    let slow = [("slow.pdf", "slow")];

    let visits = read_in_turn(&[&slow, &slow]);

    assert!(visits.iter().all(|(readings, _)| *readings == 1));
}
