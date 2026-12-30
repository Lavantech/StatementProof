use std::collections::BTreeSet;

use statementproof_application::ExportBlocker::{
    CurrencyNotStated, Disagreement, PostingDateMissing,
};
use statementproof_application::{Finding, HistoryConflict, ReviewCause, StatementFact};
use statementproof_domain::ReviewReason;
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
    let causes: [ReviewCause; 13] = [
        ReviewReason::MissingSource.into(),
        ReviewReason::UnsupportedFormat.into(),
        ReviewReason::AmbiguousSources.into(),
        ReviewReason::UnreadableSource.into(),
        ReviewReason::PossibleCsvNotRead.into(),
        CurrencyNotStated.into(),
        PostingDateMissing { line: 2 }.into(),
        Disagreement(Finding::UnreadRow { line: 2 }).into(),
        Disagreement(Finding::RowNotOnStatement { line: 2 }).into(),
        Disagreement(Finding::EntryNotInRows { page: 1, line: 2 }).into(),
        Disagreement(Finding::CurrencyDiffers { line: 2 }).into(),
        Disagreement(Finding::BalanceDateOutsidePeriod).into(),
        Disagreement(Finding::BalanceChangeDiffers).into(),
    ];
    let codes = causes.map(ReviewCause::code);

    assert_eq!(
        codes,
        [
            "source_missing",
            "source_format_unsupported",
            "sources_ambiguous",
            "source_unreadable",
            "csv_possibly_not_read",
            "currency_not_found",
            "posting_date_missing",
            "csv_row_unread",
            "csv_row_not_on_pdf",
            "pdf_entry_not_in_csv",
            "currency_differs",
            "balance_date_outside_period",
            "balance_change_differs",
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
