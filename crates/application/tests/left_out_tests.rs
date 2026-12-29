mod support;

use std::path::PathBuf;

use statementproof_application::{
    ConfirmedStatement, FileProblem, LeftOut, OwnerDecision, OwnerDecisions, RefusedFile,
    RowsLeftOut, SourceContent, SourceFile, StatementEvidence, StatementFile, StatementGroup,
    StatementIntake, left_out,
};
use statementproof_domain::{ExtractionPlan, Fingerprint, ReviewReason, StatementPeriod};
use support::{Purchase, csv_with, march, pdf_between, pdf_with};

const PURCHASES: [Purchase; 4] = [(3, 100), (12, 200), (20, 300), (28, 400)];
const PAIR: ExtractionPlan = ExtractionPlan::Csv {
    has_pdf_evidence: true,
};
const CSV_ALONE: ExtractionPlan = ExtractionPlan::Csv {
    has_pdf_evidence: false,
};

fn file(name: &str) -> StatementFile {
    StatementFile::new(PathBuf::from("inbox"), PathBuf::from(name))
}

fn csv() -> SourceFile {
    SourceFile {
        file: file("card.csv"),
        fingerprint: Fingerprint::from_sha256([1; 32]),
        content: SourceContent::Csv(Ok(csv_with(&PURCHASES))),
    }
}

fn pdf(fingerprint: u8, evidence: StatementEvidence) -> SourceFile {
    SourceFile {
        file: file("card.pdf"),
        fingerprint: Fingerprint::from_sha256([fingerprint; 32]),
        content: SourceContent::Pdf(Ok(evidence)),
    }
}

fn group(plan: ExtractionPlan, sources: Vec<SourceFile>) -> StatementGroup {
    StatementGroup { plan, sources }
}

fn found_in(groups: Vec<StatementGroup>, decisions: &OwnerDecisions) -> LeftOut {
    let intake = StatementIntake {
        groups,
        duplicates: Vec::new(),
        refused: Vec::new(),
        other_files: 0,
    };
    left_out(&intake, decisions)
}

fn rows(count: usize, first: i8, last: i8) -> LeftOut {
    LeftOut {
        rows: vec![RowsLeftOut {
            file: file("card.csv"),
            count,
            days: Some((march(first), march(last))),
        }],
        refused: Vec::new(),
    }
}

#[test]
fn a_pdf_that_covers_every_row_leaves_nothing_out() {
    let pair = group(PAIR, vec![csv(), pdf(2, pdf_with(&PURCHASES))]);

    assert_eq!(
        found_in(vec![pair], &OwnerDecisions::default()),
        LeftOut::default()
    );
}

#[test]
fn rows_outside_the_only_pdf_are_reported_with_their_days() {
    let pair = group(PAIR, vec![csv(), pdf(2, pdf_between(1, 9, &[(3, 100)]))]);

    assert_eq!(
        found_in(vec![pair], &OwnerDecisions::default()),
        rows(3, 12, 28)
    );
}

#[test]
fn a_row_one_of_the_statements_covers_is_not_left_out() {
    let groups = vec![
        group(PAIR, vec![csv(), pdf(2, pdf_between(1, 9, &[(3, 100)]))]),
        group(
            PAIR,
            vec![csv(), pdf(3, pdf_between(10, 22, &[(12, 200), (20, 300)]))],
        ),
    ];

    assert_eq!(
        found_in(groups, &OwnerDecisions::default()),
        rows(1, 28, 28)
    );
}

#[test]
fn rows_outside_the_period_the_owner_wrote_are_reported() {
    let alone = || group(CSV_ALONE, vec![csv()]);
    let nothing_decided = OwnerDecisions::default();
    assert_eq!(
        found_in(vec![alone()], &nothing_decided),
        LeftOut::default()
    );

    let decided = OwnerDecision {
        statement: ConfirmedStatement {
            period: StatementPeriod::new(march(10), march(31)),
            ..ConfirmedStatement::default()
        },
        ..nothing_decided.next(&alone().source_set())
    };
    let decisions = [decided].into_iter().collect();

    assert_eq!(found_in(vec![alone()], &decisions), rows(1, 3, 3));
}

#[test]
fn files_that_wait_for_the_owner_are_not_reported_twice() {
    let unclear = ExtractionPlan::Review(ReviewReason::AmbiguousSources);
    let waiting = group(unclear, vec![csv(), pdf(2, pdf_between(1, 9, &[(3, 100)]))]);

    assert_eq!(
        found_in(vec![waiting], &OwnerDecisions::default()),
        LeftOut::default()
    );
}

#[test]
fn files_that_were_not_opened_are_reported() {
    let refused = vec![RefusedFile {
        file: file("locked.csv"),
        problem: FileProblem::Unreadable,
    }];
    let intake = StatementIntake {
        groups: Vec::new(),
        duplicates: Vec::new(),
        refused: refused.clone(),
        other_files: 0,
    };

    assert_eq!(
        left_out(&intake, &OwnerDecisions::default()),
        LeftOut {
            rows: Vec::new(),
            refused
        }
    );
}
