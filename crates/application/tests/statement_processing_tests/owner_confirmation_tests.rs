use std::collections::BTreeSet;
use std::ops::ControlFlow;

use statementproof_application::{
    Confirmation, ConfirmedColumns, ConfirmedFacts, ConfirmedStatement, Evidence, ItemOutcome,
    ItemResult, OwnerDecision, OwnerDecisions, ReviewCause, SourceContent, SourceSet,
    StatementContents, StatementGroup, StatementHistory, assess_group, run_job, start_job,
    take_back_csv_answers,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, EntryDates, Fingerprint, SourceSign, StatementPeriod,
};

use crate::agreeing_pair::{Entry, agreeing_pair, march};
use crate::groups::{CSV_ALONE, PAIR, confirmed, intake, key, of_account, pair, source};
use crate::in_memory_store::InMemoryStore;
use crate::scripted_ai::WITHOUT_AI;

const OPENING_CENTS: i64 = 10_000;

fn entry(id: Option<&'static str>, day: i8, cents: i64) -> Entry {
    Entry {
        id,
        dates: EntryDates::Posted(march(day)),
        description: "SYNTHETIC SHOP",
        cents,
    }
}

fn pair_of(entries: &[Entry]) -> StatementGroup {
    let (statement, evidence) = agreeing_pair(entries);
    StatementGroup {
        plan: PAIR,
        sources: vec![
            source(1, SourceContent::Csv(Ok(statement))),
            source(2, SourceContent::Pdf(Ok(evidence))),
        ],
    }
}

fn csv_of(entries: &[Entry]) -> StatementGroup {
    let mut group = pair_of(entries);
    group.plan = CSV_ALONE;
    group.sources.truncate(1);
    group
}

fn owes(opening: i64, closing: i64) -> ConfirmedStatement {
    ConfirmedStatement {
        opening_balance: Some(AmountOwed::from_cents(opening)),
        closing_balance: Some(AmountOwed::from_cents(closing)),
        ..confirmed()
    }
}

fn confirming(confirmation: Confirmation) -> ConfirmedStatement {
    ConfirmedStatement {
        confirmations: BTreeSet::from([confirmation]),
        ..owes(OPENING_CENTS, OPENING_CENTS)
    }
}

fn answered(csv: ConfirmedFacts) -> InMemoryStore {
    let sources = SourceSet::from([Fingerprint::from_sha256([1; 32])]);
    InMemoryStore {
        decisions: vec![OwnerDecision {
            csv,
            ..OwnerDecisions::default().next(&sources)
        }],
        ..InMemoryStore::default()
    }
}

fn with_sign() -> ConfirmedFacts {
    ConfirmedFacts {
        source_sign: Some(SourceSign::PurchasesNegative),
        ..ConfirmedFacts::default()
    }
}

fn assess(
    store: &InMemoryStore,
    group: &StatementGroup,
    confirmed: &ConfirmedStatement,
) -> ItemResult {
    assess_group(group, confirmed, &WITHOUT_AI, store)
        .unwrap()
        .result
}

fn accepted(
    store: &InMemoryStore,
    group: &StatementGroup,
    confirmed: &ConfirmedStatement,
) -> StatementContents {
    match assess(store, group, confirmed) {
        ItemResult::New(statement) => statement.contents().clone(),
        other => panic!("{other:?}"),
    }
}

fn blocked(cause: ReviewCause) -> ItemResult {
    ItemResult::NeedsReview(BTreeSet::from([cause]))
}

fn record(store: &mut InMemoryStore, group: StatementGroup) {
    let intake = intake(vec![group]);
    let id = start_job(&intake, store).unwrap();
    let finished = run_job(&id, &intake, &WITHOUT_AI, store, &mut |_| {
        ControlFlow::Continue(())
    });
    assert_eq!(finished, Ok(ControlFlow::Continue(())));
    assert!(matches!(
        store.job.as_ref().unwrap().items[0].outcome,
        Some(ItemOutcome::Recorded(_))
    ));
}

#[test]
fn equal_balances_do_not_prove_an_answer_about_the_direction() {
    let there_and_back = [entry(None, 5, -450), entry(None, 9, 450)];
    let named = ConfirmedFacts {
        columns: Some(ConfirmedColumns::Named(vec!["Date".to_owned()])),
        ..ConfirmedFacts::default()
    };
    let unproven = blocked(ReviewCause::DirectionUnproven);

    for csv in [with_sign(), named] {
        let store = answered(csv);
        let alone = csv_of(&there_and_back);
        let values = owes(OPENING_CENTS, OPENING_CENTS);
        assert_eq!(assess(&store, &alone, &values), unproven);
        let with_pdf = pair_of(&there_and_back);
        assert_eq!(
            assess(&store, &with_pdf, &ConfirmedStatement::default()),
            unproven
        );
        let confirmed = confirming(Confirmation::Direction);
        assert_eq!(accepted(&store, &with_pdf, &confirmed).key, key("1234"));
    }
}

#[test]
fn a_direction_that_is_proven_or_never_asked_about_needs_no_confirmation() {
    let there_and_back = [entry(None, 5, -450), entry(None, 9, 450)];
    let nothing = ConfirmedStatement::default();
    let only_currency = ConfirmedFacts {
        currency: Some(Currency::Cad),
        ..ConfirmedFacts::default()
    };

    accepted(
        &InMemoryStore::default(),
        &pair_of(&there_and_back),
        &nothing,
    );
    accepted(
        &answered(only_currency),
        &pair_of(&there_and_back),
        &nothing,
    );
    accepted(
        &answered(with_sign()),
        &pair_of(&there_and_back[..1]),
        &nothing,
    );
    accepted(&answered(with_sign()), &pair_of(&[]), &nothing);
    accepted(
        &answered(with_sign()),
        &pair_of(&[entry(None, 5, 0)]),
        &nothing,
    );
}

#[test]
fn a_new_answer_about_the_csv_needs_a_new_confirmation_of_the_direction() {
    let mut group = pair_of(&[entry(None, 5, -450), entry(None, 9, 450)]);
    if let SourceContent::Pdf(Ok(evidence)) = &mut group.sources[1].content {
        evidence.closing_balance = Evidence::NotFound;
    }
    let sources = group.source_set();
    let mut store = answered(with_sign());
    let mut both = confirming(Confirmation::Direction);
    both.confirmations.insert(Confirmation::NoBankIds);
    both.closing_balance = None;
    store.decisions.push(OwnerDecision {
        statement: both,
        ..OwnerDecisions::default().next(&sources)
    });

    take_back_csv_answers(&sources, &intake(vec![group]), &WITHOUT_AI, &mut store).unwrap();

    let decisions: OwnerDecisions = store.decisions.into_iter().collect();
    assert_eq!(
        decisions.statement_facts(&sources).confirmations,
        BTreeSet::from([Confirmation::NoBankIds])
    );
}

#[test]
fn an_id_the_bank_gave_twice_is_never_exported_without_the_owner() {
    let twice = pair_of(&[entry(Some("7"), 5, -450), entry(Some("7"), 9, -300)]);
    let store = InMemoryStore::default();
    let nothing = ConfirmedStatement::default();

    assert_eq!(
        assess(&store, &twice, &nothing),
        blocked(ReviewCause::BankIdsRepeat)
    );
    let contents = accepted(&store, &twice, &confirming(Confirmation::NoBankIds));

    assert!(
        contents
            .transactions
            .iter()
            .all(|transaction| transaction.bank_id.is_none())
    );
    assert_eq!(contents.transactions.len(), 2);
}

#[test]
fn an_id_of_another_statement_is_a_repeated_id() {
    let february = |day| Date::new(2026, 2, day).unwrap();
    let (statement, mut evidence) = agreeing_pair(&[Entry {
        dates: EntryDates::Posted(february(5)),
        ..entry(Some("7"), 5, -450)
    }]);
    evidence.period = Evidence::Found {
        value: StatementPeriod::new(february(1), february(28)).unwrap(),
        page: 1,
    };
    evidence.balance_date = Evidence::Found {
        value: february(28),
        page: 1,
    };
    let february_statement = StatementGroup {
        plan: PAIR,
        sources: vec![
            source(3, SourceContent::Csv(Ok(statement))),
            source(4, SourceContent::Pdf(Ok(evidence))),
        ],
    };
    let march_statement = pair_of(&[entry(Some("7"), 5, -450)]);
    let mut store = InMemoryStore::default();
    record(&mut store, february_statement.clone());
    let nothing = ConfirmedStatement::default();

    assert_eq!(
        assess(&store, &march_statement, &nothing),
        blocked(ReviewCause::BankIdsRepeat)
    );
    assert_eq!(
        assess(&store, &february_statement, &nothing),
        ItemResult::Unchanged(store.recorded[0].revision.key.clone())
    );
    accepted(&store, &pair_of(&[entry(Some("8"), 5, -450)]), &nothing);
}

#[test]
fn a_csv_that_was_recorded_for_another_account_is_not_recorded_twice() {
    let mistyped = ConfirmedStatement {
        account: key("4321").account.into(),
        ..owes(OPENING_CENTS, OPENING_CENTS + 450)
    };
    let alone = csv_of(&[entry(None, 5, -450)]);
    let mut store = InMemoryStore {
        decisions: vec![OwnerDecision {
            statement: mistyped,
            ..OwnerDecisions::default().next(&alone.source_set())
        }],
        ..InMemoryStore::default()
    };
    record(&mut store, alone);
    assert_eq!(store.recorded_from(&SourceSet::new()).unwrap(), []);
    let with_pdf = pair_of(&[entry(None, 5, -450)]);
    let nothing = ConfirmedStatement::default();

    assert_eq!(
        assess(&store, &with_pdf, &nothing),
        blocked(ReviewCause::RecordedForAnotherAccount)
    );
    let confirmed = confirming(Confirmation::AnotherAccount);
    assert_eq!(accepted(&store, &with_pdf, &confirmed).key, key("1234"));
    let of_other_files = pair([5, 6], "CAFE", of_account("1234"));
    accepted(&store, &of_other_files, &nothing);
    let the_same_account = pair([1, 2], "SYNTHETIC SHOP", of_account("4321"));
    assert_eq!(
        assess(&store, &the_same_account, &nothing),
        ItemResult::Unchanged(key("4321"))
    );
}

#[test]
fn every_confirmation_is_found_by_its_code() {
    for confirmation in Confirmation::ALL {
        assert_eq!(
            Confirmation::from_code(confirmation.code()),
            Some(confirmation)
        );
    }
    assert_eq!(Confirmation::Direction.code(), "direction");
    assert_eq!(Confirmation::from_code("everything"), None);
}
