use statementproof_application::{
    Confirmation, ConfirmedStatement, DecisionStore, OwnerDecision, OwnerDecisions, StoreProblem,
};
use statementproof_domain::{AmountOwed, Currency, Fingerprint, MaskedAccount, StatementPeriod};
use statementproof_workspace_store::Retention::Stateless;

use crate::state::{State, day, pdf};

fn everything_answered() -> OwnerDecision {
    OwnerDecision {
        pdf: pdf(1),
        revision: 1,
        statement: ConfirmedStatement {
            account: MaskedAccount::from_printed("0042"),
            period: StatementPeriod::new(day(3, 1), day(3, 28)),
            opening_balance: Some(AmountOwed::from_cents(-1)),
            closing_balance: Some(AmountOwed::from_cents(i64::MAX)),
            balance_date: Some(day(3, 27)),
            currency: Some(Currency::Aud),
            confirmations: Confirmation::ALL.into(),
        },
    }
}

fn nothing_answered(pdf: Fingerprint) -> OwnerDecision {
    OwnerDecisions::default().next(&pdf)
}

fn closing_at(cents: i64) -> ConfirmedStatement {
    ConfirmedStatement {
        closing_balance: Some(AmountOwed::from_cents(cents)),
        ..ConfirmedStatement::default()
    }
}

fn collected(decisions: &[OwnerDecision]) -> OwnerDecisions {
    decisions.iter().cloned().collect()
}

#[test]
fn every_answer_is_there_after_a_restart() {
    let state = State::new();
    let one_answer = OwnerDecision {
        statement: closing_at(100),
        ..nothing_answered(pdf(2))
    };
    let decisions = [everything_answered(), one_answer, nothing_answered(pdf(3))];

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
        statement: closing_at(100),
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
    let other = OwnerDecision {
        statement: closing_at(100),
        ..first.clone()
    };
    state.open().record_decision(&first).unwrap();

    assert_eq!(
        state.open().record_decision(&other),
        Err(StoreProblem::ChangedMeanwhile)
    );

    assert_eq!(state.open().decisions().unwrap(), collected(&[first]));
    assert_eq!(
        state.count("owner_confirmations"),
        i64::try_from(Confirmation::ALL.len()).unwrap()
    );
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
        ("pdf_sha256", "x'00'"),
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
                PRAGMA ignore_check_constraints = true;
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
fn an_unknown_confirmation_is_reported_as_damage() {
    let state = State::new();
    state
        .open()
        .record_decision(&everything_answered())
        .unwrap();
    state
        .raw()
        .execute_batch(
            "PRAGMA ignore_check_constraints = true;
            UPDATE owner_confirmations SET confirmation = 'guessed'
            WHERE confirmation = 'direction';",
        )
        .unwrap();

    assert_eq!(state.open().decisions(), Err(StoreProblem::Damaged));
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
