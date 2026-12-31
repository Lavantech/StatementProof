use std::collections::BTreeSet;
use std::path::PathBuf;

use statementproof_application::DecisionProblem::{NothingDecided, Outdated, StillBlocked, Store};
use statementproof_application::{
    DecisionProblem, FileProblem, Finding, ItemResult, OwnerDecision, OwnerDecisions, RefusedFile,
    ReviewCause, StatementFile, StatementIntake, StatementPdf, StoreProblem, decide,
    review_statements,
};

use crate::in_memory_store::InMemoryStore;
use crate::made_up_reading::RULES;
use crate::pdfs::{
    CLOSING_CENTS, answered, intake, owing, pdf, store_of_read, without_closing_balance,
};

fn incomplete(fingerprint: u8) -> StatementPdf {
    pdf(fingerprint, "CAFE", without_closing_balance)
}

fn right_answer() -> OwnerDecision {
    answered(&incomplete(1), owing(CLOSING_CENTS))
}

fn save(
    decision: &OwnerDecision,
    pdfs: Vec<StatementPdf>,
    store: &mut InMemoryStore,
) -> Result<(), DecisionProblem> {
    decide(decision, &intake(pdfs), &RULES, store)
}

fn refuse(decision: &OwnerDecision, pdfs: Vec<StatementPdf>) -> DecisionProblem {
    let mut store = store_of_read(&pdfs.iter().collect::<Vec<_>>());
    let problem = save(decision, pdfs, &mut store).unwrap_err();
    assert_eq!(store.decisions, []);
    problem
}

#[test]
fn a_decision_that_makes_the_statement_right_is_kept() {
    let mut store = store_of_read(&[&incomplete(1)]);

    save(
        &right_answer(),
        vec![incomplete(2), incomplete(1)],
        &mut store,
    )
    .unwrap();

    assert_eq!(store.decisions, [right_answer()]);
    assert_eq!(store.recorded, []);
}

#[test]
fn a_decision_that_leaves_the_statement_wrong_is_not_kept() {
    let wrong = answered(&incomplete(1), owing(CLOSING_CENTS + 1));

    let StillBlocked(blocked) = refuse(&wrong, vec![incomplete(1)]) else {
        panic!("the decision was refused for another reason");
    };

    assert_eq!(blocked.pdf, incomplete(1));
    assert_eq!(
        blocked.assessment.result,
        ItemResult::NeedsReview(BTreeSet::from([ReviewCause::BalanceChangeDiffers]))
    );
    assert_eq!(blocked.assessment.findings, [Finding::BalanceChangeDiffers]);
}

#[test]
fn a_decision_on_an_outdated_revision_is_refused() {
    let mut store = store_of_read(&[&incomplete(1)]);
    save(&right_answer(), vec![incomplete(1)], &mut store).unwrap();

    for revision in [0, 1, 3] {
        let decision = OwnerDecision {
            revision,
            statement: owing(1),
            ..right_answer()
        };
        assert_eq!(
            save(&decision, vec![incomplete(1)], &mut store),
            Err(Outdated)
        );
    }
    assert_eq!(store.decisions, [right_answer()]);
}

#[test]
fn a_decision_can_be_changed_by_the_next_revision() {
    let wrong = answered(&incomplete(1), owing(1));
    let mut store = InMemoryStore {
        decisions: vec![wrong.clone()],
        ..store_of_read(&[&incomplete(1)])
    };
    let decisions: OwnerDecisions = store.decisions.iter().cloned().collect();
    let mut next = decisions.next(&wrong.pdf);
    assert_eq!(next.revision, 2);
    assert_eq!(next.statement, wrong.statement);
    next.statement = owing(CLOSING_CENTS);

    save(&next, vec![incomplete(1)], &mut store).unwrap();

    let decisions: OwnerDecisions = store.decisions.iter().cloned().collect();
    assert_eq!(decisions.confirmed(&wrong.pdf), next.statement);
}

#[test]
fn a_decision_without_a_new_answer_is_refused() {
    let nothing = OwnerDecisions::default().next(&incomplete(1).fingerprint);

    assert_eq!(refuse(&nothing, vec![incomplete(1)]), NothingDecided);
}

#[test]
fn a_decision_applies_only_to_the_exact_file() {
    assert_eq!(refuse(&right_answer(), vec![incomplete(2)]), Outdated);
}

#[test]
fn a_store_that_moved_on_refuses_the_decision() {
    for (problem, refusal) in [
        (StoreProblem::ChangedMeanwhile, Outdated),
        (StoreProblem::Unavailable, Store(StoreProblem::Unavailable)),
    ] {
        let mut store = InMemoryStore {
            decision_problem: Some(problem),
            ..store_of_read(&[&incomplete(1)])
        };

        assert_eq!(
            save(&right_answer(), vec![incomplete(1)], &mut store),
            Err(refusal)
        );
    }
}

#[test]
fn a_review_shows_each_statement_with_what_was_decided() {
    let store = InMemoryStore {
        decisions: vec![right_answer()],
        ..store_of_read(&[&incomplete(1), &incomplete(2)])
    };

    let locked = RefusedFile {
        file: StatementFile::new(PathBuf::from("inbox"), PathBuf::from("locked.pdf")),
        problem: FileProblem::Unreadable,
    };
    let intake = StatementIntake {
        refused: vec![locked.clone()],
        ..intake(vec![incomplete(1), incomplete(2)])
    };

    let review = review_statements(intake, &RULES, &store).unwrap();

    assert_eq!(review.refused, [locked]);
    let items = review.items;
    assert!(matches!(items[0].assessment.result, ItemResult::New(_)));
    assert_eq!(items[0].next_decision.revision, 2);
    assert_eq!(items[0].next_decision.statement, owing(CLOSING_CENTS));
    assert_eq!(
        items[1].assessment.result,
        ItemResult::NeedsReview(BTreeSet::from([ReviewCause::ClosingBalanceNotFound]))
    );
    assert_eq!(items[1].next_decision.revision, 1);
    assert_eq!(items[1].pdf, incomplete(2));
}
