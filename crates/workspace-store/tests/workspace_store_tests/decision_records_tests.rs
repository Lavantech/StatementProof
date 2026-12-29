use std::collections::BTreeSet;

use syncengine_application::{
    ConfirmedFacts, ConfirmedStatement, DateOrder, DecisionStore, OwnerDecision, OwnerDecisions,
    SourceSet, StoreProblem,
};
use syncengine_domain::{
    AmountOwed, Currency, Fingerprint, MaskedAccount, SourceSign, StatementPeriod,
};
use syncengine_workspace_store::Retention::Stateless;

use crate::state::{State, day, sources};

fn everything_answered() -> OwnerDecision {
    OwnerDecision {
        sources: sources(1),
        revision: 1,
        csv: ConfirmedFacts {
            columns: Some(vec!["Montant, net".to_owned(), "Date".to_owned()]),
            currency: Some(Currency::Usd),
            date_order: Some(DateOrder::DayFirst),
            source_sign: Some(SourceSign::PurchasesNegative),
        },
        statement: ConfirmedStatement {
            account: MaskedAccount::from_printed("0042"),
            period: StatementPeriod::new(day(3, 1), day(3, 28)),
            opening_balance: Some(AmountOwed::from_cents(-1)),
            closing_balance: Some(AmountOwed::from_cents(i64::MAX)),
            balance_date: Some(day(3, 27)),
            currency: Some(Currency::Aud),
        },
    }
}

fn nothing_answered(sources: SourceSet) -> OwnerDecision {
    OwnerDecisions::default().next(&sources)
}

fn collected(decisions: &[OwnerDecision]) -> OwnerDecisions {
    decisions.iter().cloned().collect()
}

#[test]
fn every_answer_is_there_after_a_restart() {
    let state = State::new();
    let other_answers = OwnerDecision {
        csv: ConfirmedFacts {
            columns: Some(Vec::new()),
            date_order: Some(DateOrder::MonthFirst),
            source_sign: Some(SourceSign::PurchasesPositive),
            ..ConfirmedFacts::default()
        },
        ..nothing_answered(BTreeSet::from([Fingerprint::from_sha256([2; 32])]))
    };
    let decisions = [
        everything_answered(),
        other_answers,
        nothing_answered(sources(3)),
    ];

    for decision in &decisions {
        state.open().record_decision(decision).unwrap();
    }

    assert_eq!(state.open().decisions().unwrap(), collected(&decisions));
}

#[test]
fn the_latest_revision_counts() {
    let state = State::new();
    let mut store = state.open();
    let first = everything_answered();
    let second = OwnerDecision {
        revision: 2,
        csv: ConfirmedFacts {
            columns: Some(vec!["Date".to_owned()]),
            ..ConfirmedFacts::default()
        },
        statement: ConfirmedStatement::default(),
        ..first.clone()
    };

    store.record_decision(&second).unwrap();
    store.record_decision(&first).unwrap();

    assert_eq!(store.decisions().unwrap(), collected(&[second]));
    assert_eq!(state.count("owner_decisions"), 2);
}

#[test]
fn two_decisions_on_the_same_revision_never_both_count() {
    let state = State::new();
    let first = everything_answered();
    let mut other = first.clone();
    other.csv.columns = Some(vec!["Date".to_owned()]);
    state.open().record_decision(&first).unwrap();

    assert_eq!(
        state.open().record_decision(&other),
        Err(StoreProblem::ChangedMeanwhile)
    );

    assert_eq!(state.open().decisions().unwrap(), collected(&[first]));
    assert_eq!(state.count("owner_decision_columns"), 2);
}

#[test]
fn a_decision_never_changes() {
    let state = State::new();
    state
        .open()
        .record_decision(&everything_answered())
        .unwrap();

    let changed = state
        .raw()
        .execute("UPDATE owner_decisions SET closing_cents = 0", []);

    assert!(changed.is_err());
}

#[test]
fn a_damaged_decision_is_reported() {
    for (column, value) in [
        ("sources", "'not a fingerprint'"),
        ("account_digits", "'none'"),
        ("first_day", "'2026-02-31'"),
        ("currency", "'???'"),
    ] {
        let state = State::new();
        state
            .open()
            .record_decision(&everything_answered())
            .unwrap();
        state
            .raw()
            .execute_batch(&format!(
                "DROP TRIGGER owner_decisions_never_change;
                UPDATE owner_decisions SET {column} = {value};"
            ))
            .unwrap();

        assert_eq!(
            state.open().decisions(),
            Err(StoreProblem::Damaged),
            "{column}"
        );
    }
}

#[test]
fn decisions_are_not_written_without_storage() {
    let state = State::new();
    let mut store = state.open_with(Stateless);
    let decision = everything_answered();

    store.record_decision(&decision).unwrap();

    assert_eq!(store.decisions().unwrap(), collected(&[decision]));
    assert!(!state.file().exists());
}
