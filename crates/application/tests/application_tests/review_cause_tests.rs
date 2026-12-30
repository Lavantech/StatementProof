use std::collections::BTreeSet;

use statementproof_application::{
    EvidenceProblem, Finding, HistoryConflict, ReviewCause, StatementFact,
};
use strum::IntoEnumIterator;

const DOCUMENTED: &str = include_str!("../../../../docs/domain/README.md");

#[test]
fn every_cause_is_documented() {
    for cause in ReviewCause::iter() {
        let code = cause.code();
        assert!(DOCUMENTED.contains(&format!("`{code}`")), "{code}");
    }
}

#[test]
fn every_cause_has_its_own_stable_code() {
    let codes: BTreeSet<&str> = ReviewCause::iter().map(ReviewCause::code).collect();

    assert_eq!(codes.len(), ReviewCause::iter().count());
    for cause in ReviewCause::iter() {
        assert_eq!(ReviewCause::from_code(cause.code()), Some(cause));
    }
    assert_eq!(
        ReviewCause::ClosingBalanceNotFound.code(),
        "closing_balance_not_found"
    );
    assert_eq!(ReviewCause::from_code("something_else"), None);
}

#[test]
fn only_an_unfinished_ai_reading_waits_for_ai() {
    let waiting: Vec<&str> = ReviewCause::iter()
        .filter(|cause| cause.waits_for_ai())
        .map(ReviewCause::code)
        .collect();

    assert_eq!(
        waiting,
        [
            "ai_reading_unfinished",
            "ai_unavailable",
            "ai_refused",
            "ai_declined",
            "ai_answer_unusable",
        ]
    );
}

#[test]
fn every_reason_to_stop_keeps_its_meaning() {
    let findings = [
        Finding::PostingDateMissing { row: 2 },
        Finding::RowUnread { row: 2 },
        Finding::RowNotOnPdf { row: 2 },
        Finding::EntryNotRead { page: 1, line: 2 },
        Finding::BalanceDateOutsidePeriod,
        Finding::BalanceChangeDiffers,
        Finding::DirectionUnproven { row: 2 },
    ];
    assert_eq!(
        findings.map(|finding| ReviewCause::from(finding).code()),
        [
            "posting_date_missing",
            "ai_row_unread",
            "ai_row_not_on_pdf",
            "pdf_entry_not_read_by_ai",
            "balance_date_outside_period",
            "balance_change_differs",
            "direction_unproven",
        ]
    );
    let conflicts = [
        HistoryConflict::OverlapsAnotherStatement,
        HistoryConflict::DiffersFromRecorded,
        HistoryConflict::DetailsForgotten,
    ];
    assert_eq!(
        conflicts.map(|conflict| ReviewCause::from(conflict).code()),
        [
            "overlaps_another_statement",
            "differs_from_recorded",
            "details_forgotten"
        ]
    );
}

#[test]
fn every_problem_with_a_pdf_says_what_the_owner_can_do() {
    for (problem, code) in [
        (EvidenceProblem::Damaged, "pdf_unreadable"),
        (EvidenceProblem::TextLeftOut, "pdf_unreadable"),
        (EvidenceProblem::PasswordProtected, "pdf_needs_password"),
        (EvidenceProblem::NoReadableText, "pdf_without_text"),
        (
            EvidenceProblem::NotACreditCardStatement,
            "pdf_not_a_statement",
        ),
        (EvidenceProblem::TooLarge, "pdf_too_large"),
        (EvidenceProblem::TooManyPages, "pdf_too_large"),
        (EvidenceProblem::TooMuchText, "pdf_too_large"),
        (EvidenceProblem::TookTooLong, "pdf_too_large"),
    ] {
        assert_eq!(ReviewCause::from(problem).code(), code);
    }
}

#[test]
fn a_missing_fact_and_a_contradicted_fact_stay_apart() {
    for (fact, name) in [
        (StatementFact::Account, "account"),
        (StatementFact::Period, "period"),
        (StatementFact::OpeningBalance, "opening_balance"),
        (StatementFact::ClosingBalance, "closing_balance"),
        (StatementFact::BalanceDate, "balance_date"),
        (StatementFact::Currency, "currency"),
    ] {
        let missing: ReviewCause = Finding::NotFound(fact).into();
        let contradicted: ReviewCause = Finding::Conflicting(fact).into();

        assert_eq!(missing.code(), format!("{name}_not_found"));
        assert_eq!(contradicted.code(), format!("{name}_conflicting"));
    }
}
