use std::collections::BTreeSet;

use statementproof_application::{
    Confirmation, ConfirmedColumns, ConfirmedFacts, ConfirmedStatement, DateOrder, DecisionStore,
    MatchedColumn, OwnerDecision, OwnerDecisions, SourceSet, StatementField, StoreProblem,
};
use statementproof_domain::{
    AmountOwed, Currency, Fingerprint, MaskedAccount, SourceSign, StatementPeriod,
};
use statementproof_workspace_store::Retention::Stateless;
use strum::IntoEnumIterator;

use crate::state::{State, day, sources};

fn named(names: &[&str]) -> ConfirmedColumns {
    ConfirmedColumns::Named(names.iter().map(|name| (*name).to_owned()).collect())
}

fn matched(columns: &[(&str, Option<StatementField>)]) -> ConfirmedColumns {
    let columns = columns.iter().map(|(name, field)| MatchedColumn {
        name: (*name).to_owned(),
        field: *field,
    });
    ConfirmedColumns::Matched(columns.collect())
}

fn everything_answered() -> OwnerDecision {
    OwnerDecision {
        sources: sources(1),
        revision: 1,
        csv: ConfirmedFacts {
            columns: Some(named(&["Montant, net", "Date"])),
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
            confirmations: Confirmation::ALL.into(),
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
            columns: Some(named(&[])),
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
fn a_match_of_every_field_is_there_after_a_restart() {
    let state = State::new();
    let mut columns: Vec<(&str, Option<StatementField>)> = StatementField::iter()
        .map(|field| (field.code(), Some(field)))
        .collect();
    columns.extend([("Saldo", None), ("", None)]);
    let decision = OwnerDecision {
        csv: ConfirmedFacts {
            columns: Some(matched(&columns)),
            ..ConfirmedFacts::default()
        },
        ..nothing_answered(sources(1))
    };

    state.open().record_decision(&decision).unwrap();

    assert_eq!(state.open().decisions().unwrap(), collected(&[decision]));
}

#[test]
fn a_damaged_match_is_reported() {
    for damage in ["'sideways'", "NULL"] {
        let state = State::new();
        let mut decision = nothing_answered(sources(1));
        decision.csv.columns = Some(matched(&[
            ("Datum", Some(StatementField::PostingDate)),
            ("Saldo", None),
        ]));
        state.open().record_decision(&decision).unwrap();
        let raw = state.raw();
        raw.pragma_update(None, "ignore_check_constraints", true)
            .unwrap();
        raw.execute(
            &format!("UPDATE owner_decision_columns SET field = {damage} WHERE position = 0"),
            [],
        )
        .unwrap();

        assert_eq!(state.open().decisions(), Err(StoreProblem::Damaged));
    }
}

#[test]
fn the_latest_revision_counts() {
    let state = State::new();
    let mut store = state.open();
    let first = everything_answered();
    let second = OwnerDecision {
        revision: 2,
        csv: ConfirmedFacts {
            columns: Some(named(&["Date"])),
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
    other.csv.columns = Some(named(&["Date"]));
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

#[test]
fn decisions_come_back_in_the_order_they_were_made() {
    let state = State::new();
    let with = |file, field| OwnerDecision {
        csv: ConfirmedFacts {
            columns: Some(matched(&[("Datum", Some(field))])),
            ..ConfirmedFacts::default()
        },
        ..nothing_answered(sources(file))
    };
    let earlier = with(9, StatementField::PostingDate);
    let later = with(1, StatementField::TransactionDate);
    let mut store = state.open();
    store.record_decision(&earlier).unwrap();
    store.record_decision(&later).unwrap();

    let decisions = store.decisions().unwrap();

    assert_eq!(decisions, collected(&[earlier.clone(), later.clone()]));
    assert_ne!(decisions, collected(&[later, earlier]));
}
