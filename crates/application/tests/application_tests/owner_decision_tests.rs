use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use statementproof_application::DecisionProblem::{
    NothingDecided, Outdated, StillBlocked, Store, TooManyFiles as TooMany,
};
use statementproof_application::ExportBlocker::Disagreement;
use statementproof_application::MissingFact::{
    Columns, Currency as CsvCurrency, DateOrder as Order,
};
use statementproof_application::{
    ConfirmedColumns, ConfirmedFacts, ConfirmedStatement, DateOrder, DecisionProblem, Finding,
    ItemResult, MissingFact, OwnerDecision, OwnerDecisions, ReviewCause, SourceContent, SourceSet,
    StatementGroup, StatementProblem, StoreProblem, TooManyFiles, decide, review_statements,
};
use statementproof_domain::{AmountOwed, Currency, ExtractionPlan, Fingerprint, ReviewReason};

use crate::groups::{CLOSING_CENTS, confirmed, csv_alone, intake, pair, source};
use crate::in_memory_store::InMemoryStore;
use crate::scripted_ai::WITHOUT_AI;

fn decision(group: &StatementGroup) -> OwnerDecision {
    OwnerDecisions::default().next(&group.source_set())
}

fn about_the_statement(group: &StatementGroup) -> OwnerDecision {
    OwnerDecision {
        statement: confirmed(),
        ..decision(group)
    }
}

fn about_the_csv(facts: ConfirmedFacts) -> OwnerDecision {
    OwnerDecision {
        csv: facts,
        ..decision(&csv_alone(1))
    }
}

fn in_canadian_dollars() -> ConfirmedFacts {
    ConfirmedFacts {
        currency: Some(Currency::Cad),
        ..ConfirmedFacts::default()
    }
}

fn containing(content: SourceContent) -> StatementGroup {
    StatementGroup {
        plan: ExtractionPlan::Review(ReviewReason::UnreadableSource),
        sources: vec![source(1, content)],
    }
}

fn still_asking(missing: &[MissingFact]) -> StatementGroup {
    let problem = StatementProblem::NeedsConfirmation(missing.to_vec());
    containing(SourceContent::Csv(Err(problem)))
}

fn save(
    decision: &OwnerDecision,
    groups: Vec<StatementGroup>,
    store: &mut InMemoryStore,
) -> Result<(), DecisionProblem> {
    decide(decision, |_| Ok(intake(groups)), &WITHOUT_AI, store)
}

fn refuse(decision: &OwnerDecision, groups: Vec<StatementGroup>) -> DecisionProblem {
    let mut store = InMemoryStore::default();
    let problem = save(decision, groups, &mut store).unwrap_err();
    assert_eq!(store.decisions, []);
    problem
}

#[test]
fn a_decision_that_makes_the_statement_right_is_kept() {
    let mut store = InMemoryStore::default();
    let decision = about_the_statement(&csv_alone(1));

    save(&decision, vec![csv_alone(2), csv_alone(1)], &mut store).unwrap();

    assert_eq!(store.decisions, [decision]);
    assert_eq!(store.recorded, []);
}

#[test]
fn a_decision_that_leaves_the_statement_wrong_is_not_kept() {
    let mut decision = about_the_statement(&csv_alone(1));
    decision.statement.closing_balance = Some(AmountOwed::from_cents(CLOSING_CENTS + 1));

    let StillBlocked(blocked) = refuse(&decision, vec![csv_alone(1)]) else {
        panic!("the decision was refused for another reason");
    };

    assert_eq!(blocked.group, csv_alone(1));
    assert_eq!(
        blocked.assessment.result,
        ItemResult::NeedsReview(BTreeSet::from([ReviewCause::BalanceChangeDiffers]))
    );
    assert_eq!(
        blocked.assessment.blockers,
        [Disagreement(Finding::BalanceChangeDiffers)]
    );
}

#[test]
fn a_decision_on_an_outdated_revision_is_refused() {
    let first = about_the_statement(&csv_alone(1));
    let mut store = InMemoryStore::default();
    save(&first, vec![csv_alone(1)], &mut store).unwrap();
    let mut other = first.clone();
    other.statement.account = None;

    for revision in [0, 1, 3] {
        let decision = OwnerDecision {
            revision,
            ..other.clone()
        };
        assert_eq!(
            save(&decision, vec![csv_alone(1)], &mut store),
            Err(Outdated)
        );
    }
    assert_eq!(store.decisions, [first]);
}

#[test]
fn a_decision_can_be_changed_by_the_next_revision() {
    let group = pair([1, 2], "CAFE", |evidence| {
        evidence.closing_balance = statementproof_application::Evidence::NotFound;
    });
    let sources = group.source_set();
    let mut store = InMemoryStore {
        decisions: vec![OwnerDecision {
            statement: ConfirmedStatement {
                closing_balance: Some(AmountOwed::from_cents(1)),
                ..ConfirmedStatement::default()
            },
            ..decision(&group)
        }],
        ..InMemoryStore::default()
    };
    let decisions: OwnerDecisions = store.decisions.iter().cloned().collect();
    let mut next = decisions.next(&sources);
    assert_eq!(next.revision, 2);
    assert_eq!(next.statement, store.decisions[0].statement);
    next.statement.closing_balance = Some(AmountOwed::from_cents(CLOSING_CENTS));

    save(&next, vec![group], &mut store).unwrap();

    let decisions: OwnerDecisions = store.decisions.iter().cloned().collect();
    assert_eq!(decisions.statement_facts(&sources), next.statement);
}

#[test]
fn a_decision_without_a_new_answer_is_refused() {
    assert_eq!(
        refuse(&decision(&csv_alone(1)), vec![csv_alone(1)]),
        NothingDecided
    );
    assert_eq!(
        refuse(&about_the_csv(ConfirmedFacts::default()), vec![]),
        NothingDecided
    );
}

#[test]
fn a_decision_applies_only_to_the_exact_files() {
    for changed in [
        csv_alone(2),
        pair([1, 2], "CAFE", |_| {}),
        still_asking(&[Order]),
    ] {
        let decision = about_the_statement(&pair([1, 3], "CAFE", |_| {}));

        assert_eq!(refuse(&decision, vec![changed]), Outdated);
    }
    assert_eq!(
        refuse(&about_the_csv(in_canadian_dollars()), vec![csv_alone(2)]),
        Outdated
    );
}

#[test]
fn the_csv_is_read_again_with_the_new_answer() {
    let seen = RefCell::new(BTreeMap::new());
    let decision = about_the_csv(in_canadian_dollars());
    let mut store = InMemoryStore::default();

    let decided = decide(
        &decision,
        |facts| {
            seen.replace(facts.clone());
            Ok(intake(vec![csv_alone(1)]))
        },
        &WITHOUT_AI,
        &mut store,
    );

    assert_eq!(decided, Ok(()));
    assert_eq!(
        seen.into_inner(),
        BTreeMap::from([(Fingerprint::from_sha256([1; 32]), in_canadian_dollars())])
    );
    assert_eq!(store.decisions, [decision]);
}

#[test]
fn one_answer_is_kept_while_other_questions_are_open() {
    let mut store = InMemoryStore::default();
    let decision = about_the_csv(in_canadian_dollars());

    save(&decision, vec![still_asking(&[Order])], &mut store).unwrap();

    assert_eq!(store.decisions, [decision]);
}

#[test]
fn an_answer_the_csv_contradicts_is_not_kept() {
    let decision = about_the_csv(ConfirmedFacts {
        columns: Some(ConfirmedColumns::Named(vec!["Date".to_owned()])),
        date_order: Some(DateOrder::DayFirst),
        ..in_canadian_dollars()
    });
    let assert_unreadable = |after: StatementGroup| {
        let StillBlocked(blocked) = refuse(&decision, vec![after.clone()]) else {
            panic!("the decision was refused for another reason");
        };
        assert_eq!(blocked.group, after);
        assert_eq!(
            blocked.assessment.result,
            ItemResult::NeedsReview(BTreeSet::from([ReviewCause::SourceUnreadable]))
        );
        assert_eq!(blocked.assessment.blockers, []);
    };

    for content in [
        SourceContent::Csv(Err(StatementProblem::UnrecognizedLayout)),
        SourceContent::NoReader(statementproof_domain::SourceFormat::Csv),
    ] {
        assert_unreadable(containing(content));
    }
    for missing in [CsvCurrency, Columns, Order] {
        assert_unreadable(still_asking(&[missing]));
    }
}

#[test]
fn a_store_that_moved_on_refuses_the_decision() {
    for (problem, refusal) in [
        (StoreProblem::ChangedMeanwhile, Outdated),
        (StoreProblem::Unavailable, Store(StoreProblem::Unavailable)),
    ] {
        let mut store = InMemoryStore {
            decision_problem: Some(problem),
            ..InMemoryStore::default()
        };

        assert_eq!(
            save(
                &about_the_statement(&csv_alone(1)),
                vec![csv_alone(1)],
                &mut store
            ),
            Err(refusal)
        );
    }
}

#[test]
fn too_many_files_keep_nothing() {
    let mut store = InMemoryStore::default();

    let refusal = decide(
        &about_the_statement(&csv_alone(1)),
        |_| Err(TooManyFiles),
        &WITHOUT_AI,
        &mut store,
    );

    assert_eq!(refusal, Err(TooMany));
    assert_eq!(store.decisions, []);
}

#[test]
fn facts_about_a_csv_come_only_from_decisions_about_that_file() {
    let of_a_pair = OwnerDecision {
        csv: in_canadian_dollars(),
        ..decision(&pair([1, 2], "CAFE", |_| {}))
    };
    let of_a_file = OwnerDecision {
        sources: SourceSet::from([Fingerprint::from_sha256([3; 32])]),
        ..of_a_pair.clone()
    };

    let decisions: OwnerDecisions = [of_a_pair, of_a_file].into_iter().collect();

    assert_eq!(
        decisions.csv_facts(),
        BTreeMap::from([(Fingerprint::from_sha256([3; 32]), in_canadian_dollars())])
    );
}

#[test]
fn a_review_shows_each_statement_with_what_was_decided() {
    let first = about_the_statement(&csv_alone(1));
    let store = InMemoryStore {
        decisions: vec![first.clone()],
        ..InMemoryStore::default()
    };

    let items = review_statements(
        intake(vec![csv_alone(1), csv_alone(2)]),
        &WITHOUT_AI,
        &store,
    )
    .unwrap()
    .items;

    assert!(matches!(items[0].assessment.result, ItemResult::New(_)));
    assert_eq!(items[0].next_decision.revision, 2);
    assert_eq!(items[0].next_decision.statement, first.statement);
    assert_eq!(
        items[1].assessment.result,
        ItemResult::NeedsReview(BTreeSet::from([ReviewCause::PdfMissing]))
    );
    assert_eq!(items[1].next_decision, decision(&csv_alone(2)));
    assert_eq!(items[1].group.source_set(), csv_alone(2).source_set());
}
