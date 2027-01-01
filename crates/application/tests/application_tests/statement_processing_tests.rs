use std::collections::BTreeSet;

use statementproof_application::ItemResult::{Corrected, NeedsReview, New, Unchanged};
use statementproof_application::{
    Evidence, EvidenceProblem, ItemResult, NoEvidence, ReviewCause, StatementIntake, StatementPdf,
    StoreProblem, process_statements,
};
use statementproof_domain::AmountOwed;

use crate::in_memory_store::InMemoryStore;
use crate::made_up_reading::RULES;
use crate::pdfs::{
    CLOSING_CENTS, OPENING_CENTS, answered, intake, key, of_account, owing, pdf, read_all_pages,
    without_closing_balance,
};

fn read(pdfs: Vec<StatementPdf>, store: &mut InMemoryStore) -> StatementIntake {
    for pdf in &pdfs {
        read_all_pages(pdf, store);
    }
    intake(pdfs)
}

fn process(store: &mut InMemoryStore, pdfs: Vec<StatementPdf>) -> Vec<ItemResult> {
    let intake = read(pdfs, store);
    let items = process_statements(intake, &RULES, store).unwrap().items;
    items
        .into_iter()
        .map(|item| item.assessment.result)
        .collect()
}

fn found_on_page_one(cents: i64) -> Evidence<AmountOwed> {
    Evidence::Found {
        value: AmountOwed::from_cents(cents),
        page: 1,
    }
}

fn review(cause: ReviewCause) -> ItemResult {
    NeedsReview(BTreeSet::from([cause]))
}

#[test]
fn a_statement_is_recorded_once_and_corrected_later() {
    let mut store = InMemoryStore::default();
    let cafe = |fingerprint| vec![pdf(fingerprint, "CAFE", |_| {})];
    let restated = pdf(3, "CAFE NORTH", |evidence| {
        evidence.opening_balance = found_on_page_one(OPENING_CENTS + 100);
        evidence.closing_balance = found_on_page_one(CLOSING_CENTS + 100);
    });

    assert!(matches!(process(&mut store, cafe(1))[..], [New(_)]));
    assert_eq!(process(&mut store, cafe(2)), [Unchanged(key("1234"))]);
    assert!(matches!(
        process(&mut store, vec![restated])[..],
        [Corrected(_)]
    ));
    assert_eq!(store.recorded.len(), 1);
    assert_eq!(store.recorded[0].revision.revision, 2);
}

#[test]
fn a_pdf_that_is_already_recorded_is_not_recorded_again() {
    let mut known = pdf(1, "CAFE", |_| {});
    known.evidence = Err(NoEvidence::AlreadyRecorded(key("1234")));
    let mut store = InMemoryStore {
        fails_at: Some(known.fingerprint),
        ..InMemoryStore::default()
    };

    let review = process_statements(intake(vec![known]), &RULES, &mut store).unwrap();

    assert_eq!(review.items[0].assessment.result, Unchanged(key("1234")));
    assert_eq!(review.recorded(), BTreeSet::from([&key("1234")]));
}

#[test]
fn a_review_names_every_statement_it_recorded() {
    let mut store = InMemoryStore::default();
    let restated = pdf(3, "CAFE NORTH", |evidence| {
        evidence.opening_balance = found_on_page_one(OPENING_CENTS + 100);
        evidence.closing_balance = found_on_page_one(CLOSING_CENTS + 100);
    });

    for known in [pdf(1, "CAFE", |_| {}), pdf(2, "CAFE", |_| {}), restated] {
        let mut damaged = pdf(9, "CAFE", |_| {});
        damaged.evidence = Err(NoEvidence::Problem(EvidenceProblem::Damaged));
        let intake = read(vec![known, damaged], &mut store);

        let review = process_statements(intake, &RULES, &mut store).unwrap();

        assert_eq!(review.recorded(), BTreeSet::from([&key("1234")]));
    }
}

#[test]
fn a_blocked_statement_does_not_stop_the_next_one() {
    let mut store = InMemoryStore::default();
    let mut damaged = pdf(2, "CAFE", |_| {});
    damaged.evidence = Err(NoEvidence::Problem(EvidenceProblem::Damaged));

    let results = process(
        &mut store,
        vec![
            pdf(1, "CAFE", without_closing_balance),
            damaged,
            pdf(3, "CAFE", of_account("9876")),
        ],
    );

    assert_eq!(
        results[..2],
        [
            review(ReviewCause::ClosingBalanceNotFound),
            review(ReviewCause::PdfUnreadable),
        ]
    );
    assert!(matches!(results[2..], [New(_)]));
    assert_eq!(store.recorded[0].revision.key, key("9876"));
}

#[test]
fn a_statement_waits_until_its_pages_are_read() {
    let intake = intake(vec![pdf(1, "CAFE", |_| {})]);
    let mut store = InMemoryStore::default();

    let review_of_all = process_statements(intake, &RULES, &mut store).unwrap();

    assert_eq!(
        review_of_all.items[0].assessment.result,
        review(ReviewCause::PagesNotRead)
    );
    assert_eq!(store.recorded, []);
}

#[test]
fn a_conflict_with_the_history_goes_to_review() {
    let mut store = InMemoryStore::default();
    process(&mut store, vec![pdf(1, "CAFE", |_| {})]);
    store.recorded[0].details = None;

    assert_eq!(
        process(&mut store, vec![pdf(1, "CAFE", |_| {})]),
        [review(ReviewCause::DetailsForgotten)]
    );
}

#[test]
fn a_result_that_cannot_be_saved_leaves_the_ones_before() {
    let accounts = ["1111", "2222", "3333"];
    let pdfs = || -> Vec<StatementPdf> {
        let numbers = (1..).zip(accounts);
        numbers
            .map(|(number, digits)| pdf(number, "CAFE", of_account(digits)))
            .collect()
    };
    let mut store = InMemoryStore {
        fails_at: Some(pdfs()[1].fingerprint),
        ..InMemoryStore::default()
    };
    let intake = read(pdfs(), &mut store);

    let stopped = process_statements(intake, &RULES, &mut store);

    assert_eq!(stopped.unwrap_err(), StoreProblem::Unavailable);
    assert_eq!(store.recorded.len(), 1);
    store.fails_at = None;
    let results = process(&mut store, pdfs());
    assert_eq!(results[0], Unchanged(key("1111")));
    assert!(matches!(results[1..], [New(_), New(_)]));
}

#[test]
fn a_statement_that_another_program_recorded_meanwhile_is_looked_at_again() {
    let cafe = || vec![pdf(1, "CAFE", |_| {})];
    let mut theirs = InMemoryStore::default();
    process(&mut theirs, cafe());
    let mut store = InMemoryStore {
        other_program: Some(Box::new(|store| store.recorded = theirs.recorded)),
        ..InMemoryStore::default()
    };

    assert_eq!(process(&mut store, cafe()), [Unchanged(key("1234"))]);
    assert_eq!(store.recorded[0].revision.revision, 1);
}

#[test]
fn processing_stops_when_the_workspace_changes_every_time_it_looks() {
    fn change(store: &mut InMemoryStore) {
        store.other_program = Some(Box::new(change));
    }
    let mut store = InMemoryStore {
        other_program: Some(Box::new(change)),
        ..InMemoryStore::default()
    };
    let intake = read(vec![pdf(1, "CAFE", |_| {})], &mut store);

    assert_eq!(
        process_statements(intake, &RULES, &mut store).unwrap_err(),
        StoreProblem::ChangedMeanwhile
    );
    assert_eq!(store.recorded, []);
}

#[test]
fn a_statement_the_owner_completed_is_recorded() {
    let incomplete = |number| pdf(number, "CAFE", without_closing_balance);
    let mut store = InMemoryStore::default();
    assert_eq!(
        process(&mut store, vec![incomplete(1)]),
        [review(ReviewCause::ClosingBalanceNotFound)]
    );

    store.decisions = vec![answered(&incomplete(1), owing(CLOSING_CENTS))];

    assert!(matches!(
        process(&mut store, vec![incomplete(1)])[..],
        [New(_)]
    ));
}
