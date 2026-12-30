use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::symlink;

use statementproof_application::{
    EvidenceMemory, FileProblem, Finding, Reconciliation, SourceFile, StatementGroup,
    StatementIntake, StatementReaders, reconcile, take_in_statements,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::{ExtractionPlan, ReviewReason};
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_statement_files::{DeclaredFolders, Workspaces};
use tempfile::TempDir;

use crate::pdf::statement_pdf;

const CSV: &str = "\
Transaction Date,Posting Date,Description,Debit (CAD),Credit (CAD)
2026-11-16,2026-11-17,SYNTHETIC GROCER,84.75,
2026-12-01,2026-12-02,SYNTHETIC HOTEL,1000.05,
2026-12-03,2026-12-03,Payment - thank you,,100.05
2026-12-13,2026-12-14,SYNTHETIC SHOP,100.00,
";
const PDF: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$100.00|$1,184.75|$10.00
Trans date|Post date|Description|Amount (CAD)
Nov 16|Nov 17|SYNTHETIC GROCER|$84.75
Dec 1|Dec 2|SYNTHETIC HOTEL|$1,000.05
Dec 3|Dec 3|Payment – thank you|–$100.05
Dec 13|Dec 14|SYNTHETIC SHOP|$100.00";
const PDF_OF_ANOTHER_CARD: &str = "\
Statement period: Nov 15, 2026 – Dec 14, 2026
Account number: **** **** **** 9876
Previous balance|New balance|Minimum payment
$0.00|$61.25|$10.00
Trans date|Post date|Description|Amount (CAD)
Nov 20|Nov 21|SYNTHETIC CAFE|$11.25
Dec 5|Dec 6|SYNTHETIC BOOKSHOP|$50.00";
const NEXT_PDF: &str = "\
Statement period: Dec 15, 2026 – Jan 14, 2027
Account number: **** **** **** 1234
Previous balance|New balance|Minimum payment
$1,184.75|$1,597.05|$10.00
Trans date|Post date|Description|Amount (CAD)
Dec 20|Dec 21|SYNTHETIC GARAGE|$412.30";
const PAIR: ExtractionPlan = ExtractionPlan::Csv {
    has_pdf_evidence: true,
};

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
        let readers = StatementReaders {
            detectors: &[&CsvStatementReader, &PdfStatementReader],
            csv: &CsvStatementReader,
            pdf: &PdfStatementReader,
            already_read: &EvidenceMemory::default(),
        };
        take_in_statements(
            workspaces.get(workspace).unwrap().statements(),
            &readers,
            &BTreeMap::new(),
        )
        .unwrap()
    }
}

fn name(source: &SourceFile) -> &str {
    source.file.path().to_str().unwrap()
}

fn plans(intake: &StatementIntake) -> Vec<(Vec<&str>, ExtractionPlan)> {
    intake
        .groups
        .iter()
        .map(|group| (group.sources.iter().map(name).collect(), group.plan))
        .collect()
}

fn check(group: &StatementGroup) -> Reconciliation {
    let sources = &group.sources;
    let statement = sources.iter().find_map(|source| source.content.statement());
    let evidence = sources.iter().find_map(|source| source.content.evidence());
    reconcile(statement.unwrap(), evidence.unwrap())
}

#[test]
fn a_csv_is_paired_with_its_pdf_by_content_and_not_by_name() {
    let owner = Owner::new();
    owner.write("personal/december.csv", CSV.as_bytes());
    owner.write(
        "personal/december.pdf",
        &statement_pdf(&[PDF_OF_ANOTHER_CARD]),
    );
    owner.write("personal/document-7.pdf", &statement_pdf(&[PDF]));

    let intake = owner.take_in("personal");

    assert_eq!(
        plans(&intake),
        [
            (vec!["december.csv", "document-7.pdf"], PAIR),
            (vec!["december.pdf"], ExtractionPlan::PdfOnly),
        ]
    );
    assert_eq!(check(&intake.groups[0]).findings, []);
}

#[test]
fn a_csv_over_two_statements_is_checked_against_both_pdfs() {
    let owner = Owner::new();
    let longer = format!(
        "{CSV}2026-12-20,2026-12-21,SYNTHETIC GARAGE,412.30,\n\
         2027-01-16,2027-01-17,SYNTHETIC LAUNDRY,8.00,\n"
    );
    owner.write("personal/both.csv", longer.as_bytes());
    owner.write("personal/december.pdf", &statement_pdf(&[PDF]));
    owner.write("personal/january.pdf", &statement_pdf(&[NEXT_PDF]));

    let intake = owner.take_in("personal");

    assert_eq!(
        plans(&intake),
        [
            (vec!["both.csv", "december.pdf"], PAIR),
            (vec!["both.csv", "january.pdf"], PAIR),
        ]
    );
    let checks: Vec<Reconciliation> = intake.groups.iter().map(check).collect();
    let agrees_except = |rows_not_covered: &[u64]| Reconciliation {
        findings: Vec::new(),
        rows_not_covered: rows_not_covered.to_vec(),
        unproven_posting_dates: BTreeSet::new(),
    };
    assert_eq!(
        checks,
        [agrees_except(&[6, 7]), agrees_except(&[2, 3, 4, 5, 7])]
    );
}

#[test]
fn a_contradiction_is_reported_and_does_not_break_the_pair() {
    let owner = Owner::new();
    owner.write("personal/a.csv", CSV.replace("84.75", "84.57").as_bytes());
    owner.write("personal/a.pdf", &statement_pdf(&[PDF]));

    let intake = owner.take_in("personal");

    assert_eq!(plans(&intake), [(vec!["a.csv", "a.pdf"], PAIR)]);
    let findings = check(&intake.groups[0]).findings;
    assert!(findings.contains(&Finding::BalanceChangeDiffers));
}

#[test]
fn a_pdf_downloaded_twice_with_different_bytes_goes_to_review() {
    let owner = Owner::new();
    let first_download = statement_pdf(&[PDF]);
    let second_download = statement_pdf(&[PDF, "Page 2 of 2"]);
    assert_ne!(first_download, second_download);
    owner.write("personal/a.csv", CSV.as_bytes());
    owner.write("personal/a.pdf", &first_download);
    owner.write("personal/b.pdf", &second_download);

    assert_eq!(
        plans(&owner.take_in("personal")),
        [(
            vec!["a.csv", "a.pdf", "b.pdf"],
            ExtractionPlan::Review(ReviewReason::AmbiguousSources)
        )]
    );
}

#[test]
fn an_exact_copy_is_set_aside() {
    let owner = Owner::new();
    owner.write("personal/a.csv", CSV.as_bytes());
    owner.write("personal/a (1).csv", CSV.as_bytes());
    owner.write("personal/a.pdf", &statement_pdf(&[PDF]));

    let intake = owner.take_in("personal");

    assert_eq!(plans(&intake), [(vec!["a (1).csv", "a.pdf"], PAIR)]);
    assert_eq!(intake.duplicates.len(), 1);
}

#[test]
fn a_missing_pdf_leaves_a_csv_without_evidence() {
    let owner = Owner::new();
    owner.write("personal/a.csv", CSV.as_bytes());

    assert_eq!(
        plans(&owner.take_in("personal")),
        [(
            vec!["a.csv"],
            ExtractionPlan::Csv {
                has_pdf_evidence: false
            }
        )]
    );
}

#[test]
fn a_csv_is_never_paired_with_a_pdf_of_another_workspace() {
    let owner = Owner::new();
    owner.write("personal/a.csv", CSV.as_bytes());
    owner.write("business/a.pdf", &statement_pdf(&[PDF]));
    symlink(
        "../business/a.pdf",
        owner.root.path().join("personal/a.pdf"),
    )
    .unwrap();

    let intake = owner.take_in("personal");

    assert_eq!(intake.groups.len(), 1);
    assert_eq!(intake.groups[0].sources.len(), 1);
    assert_eq!(intake.refused[0].problem, FileProblem::OutsideFolder);
}

#[test]
fn a_changed_csv_layout_never_turns_its_pdf_into_a_pdf_only_statement() {
    let owner = Owner::new();
    owner.write(
        "personal/a.csv",
        CSV.replace("Description", "Text").as_bytes(),
    );
    owner.write("personal/a.pdf", &statement_pdf(&[PDF]));

    assert_eq!(
        plans(&owner.take_in("personal")),
        [
            (
                vec!["a.csv"],
                ExtractionPlan::Review(ReviewReason::UnreadableSource)
            ),
            (
                vec!["a.pdf"],
                ExtractionPlan::Review(ReviewReason::PossibleCsvNotRead)
            ),
        ]
    );
}
