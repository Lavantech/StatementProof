use std::collections::BTreeSet;
use std::fs;

use crate::correction::correction;
use crate::exports::{export, export_as, exported, not_exported};
use crate::state::{State, cafe, key, record, refund, sources, statement};
use statementproof_application::ExportFormat::{Csv, Ofx};
use statementproof_application::{JobStore, StatementHistory};
use statementproof_domain::AmountOwed;
use statementproof_workspace_store::Retention::{self, Hybrid, Persistent, Stateless};

const RIGHT_AFTER_EXPORT: Retention = Hybrid {
    days_after_export: 0,
};
const A_WEEK_AFTER_EXPORT: Retention = Hybrid {
    days_after_export: 7,
};

fn exported_statement() -> State {
    let state = State::new();
    let mut store = state.open();
    record(
        &mut store,
        &statement(key("1234", 3), vec![cafe(), refund()]),
    );
    export(&mut store, 1, &[0, 1]).unwrap();
    state
}

fn has_details(state: &State, retention: Retention) -> bool {
    let statements = state.open_with(retention).statements().unwrap();
    assert_eq!(statements.len(), 1);
    statements[0].details.is_some()
}

#[test]
fn everything_is_kept_by_default() {
    assert_eq!(Retention::default(), Persistent);
    assert!(has_details(&exported_statement(), Persistent));
}

#[test]
fn details_are_forgotten_some_days_after_their_export() {
    let state = exported_statement();
    let export_was = |days: i64| {
        let seconds = days * 86_400;
        let query = "UPDATE exports SET exported_at = unixepoch() - ?1";
        state.raw().execute(query, [seconds]).unwrap();
    };

    export_was(6);
    assert!(has_details(&state, A_WEEK_AFTER_EXPORT));
    export_was(7);
    assert!(has_details(&state, Persistent));
    assert!(!has_details(&state, A_WEEK_AFTER_EXPORT));
}

#[test]
fn exporting_again_does_not_postpone_forgetting() {
    let state = exported_statement();
    let a_week_ago = "UPDATE exports SET exported_at = unixepoch() - 7 * 86400";
    state.raw().execute(a_week_ago, []).unwrap();

    export(&mut state.open(), 1, &[0, 1]).unwrap();

    assert!(!has_details(&state, A_WEEK_AFTER_EXPORT));
}

#[test]
fn a_transaction_exported_later_keeps_the_details_longer() {
    let state = State::new();
    let mut store = state.open();
    record(
        &mut store,
        &statement(key("1234", 3), vec![cafe(), refund()]),
    );
    export(&mut store, 1, &[0]).unwrap();
    let a_week_ago = "UPDATE exports SET exported_at = unixepoch() - 7 * 86400";
    state.raw().execute(a_week_ago, []).unwrap();

    export(&mut store, 1, &[1]).unwrap();

    assert!(has_details(&state, A_WEEK_AFTER_EXPORT));
}

#[test]
fn a_new_job_forgets_without_opening_the_database_again() {
    let state = State::new();
    let mut store = state.open_with(RIGHT_AFTER_EXPORT);
    record(
        &mut store,
        &statement(key("1234", 3), vec![cafe(), refund()]),
    );
    export(&mut store, 1, &[0, 1]).unwrap();
    assert!(store.statements().unwrap()[0].details.is_some());

    store.start_job(&[sources(2)]).unwrap();

    assert_eq!(store.statements().unwrap()[0].details, None);
}

#[test]
fn forgetting_keeps_what_recognizes_the_statement() {
    let state = exported_statement();

    let store = state.open_with(RIGHT_AFTER_EXPORT);

    let forgotten = &store.statements().unwrap()[0];
    assert_eq!(forgotten.revision.key, key("1234", 3));
    assert_eq!(forgotten.opening_balance, AmountOwed::from_cents(10_000));
    assert_eq!(forgotten.closing_balance, AmountOwed::from_cents(10_443));
    assert_eq!(forgotten.details, None);
    assert_eq!(state.count("exports"), 1);
    assert_eq!(state.count("transaction_revisions"), 0);
}

#[test]
fn forgetting_keeps_which_format_still_misses_a_correction() {
    let state = State::new();
    let mut store = state.open();
    record(
        &mut store,
        &statement(key("1234", 3), vec![cafe(), refund()]),
    );
    for format in [Ofx, Csv] {
        export_as(format, &mut store, 1, &[0, 1]).unwrap();
    }
    let mut corrected = refund();
    corrected.description = "SYNTHETIC REFUND NORTH".to_owned();
    let corrected = statement(key("1234", 3), vec![cafe(), corrected]);
    let job = store.start_job(&[sources(1)]).unwrap();
    store
        .finish_item(&job, 0, &correction(corrected, &[1]))
        .unwrap();
    export_as(Ofx, &mut store, 2, &[1]).unwrap();

    let store = state.open_with(RIGHT_AFTER_EXPORT);

    assert_eq!(store.statements().unwrap()[0].details, None);
    assert_eq!(
        exported(&store),
        [(Ofx, BTreeSet::from([0, 1])), (Csv, BTreeSet::from([0]))]
    );
}

#[test]
fn forgotten_text_is_gone_from_the_file() {
    let state = exported_statement();
    let contains = |text: &str| {
        let file = fs::read(state.file()).unwrap();
        file.windows(text.len()).any(|part| part == text.as_bytes())
    };

    assert!(contains("SYNTHETIC REFUND"));
    state.open_with(RIGHT_AFTER_EXPORT);
    assert!(!contains("SYNTHETIC REFUND"));
}

#[test]
fn a_transaction_that_was_not_exported_is_never_forgotten() {
    let state = State::new();
    let mut store = state.open();
    record(
        &mut store,
        &statement(key("1234", 3), vec![cafe(), refund()]),
    );
    assert!(has_details(&state, RIGHT_AFTER_EXPORT));

    export(&mut store, 1, &[0]).unwrap();
    assert!(has_details(&state, RIGHT_AFTER_EXPORT));

    export(&mut store, 1, &[1]).unwrap();
    let mut corrected = refund();
    corrected.description = "SYNTHETIC REFUND NORTH".to_owned();
    let corrected = statement(key("1234", 3), vec![cafe(), corrected]);
    let job = store.start_job(&[sources(1)]).unwrap();
    store
        .finish_item(&job, 0, &correction(corrected, &[1]))
        .unwrap();
    assert!(has_details(&state, RIGHT_AFTER_EXPORT));
    assert_eq!(not_exported(&store), [1]);
}

#[test]
fn nothing_is_written_without_storage() {
    let state = State::new();
    let mut store = state.open_with(Stateless);

    record(&mut store, &statement(key("1234", 3), vec![cafe()]));

    assert_eq!(store.statements().unwrap().len(), 1);
    assert!(!state.file().exists());
    assert_eq!(state.open_with(Stateless).statements().unwrap(), []);
}
