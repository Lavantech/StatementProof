#[path = "support/correction.rs"]
mod correction;
mod support;

use std::collections::BTreeSet;

use correction::correction;
use support::{State, cafe, finish, key, record, refund, sources, statement};
use syncengine_application::ItemOutcome::{Corrected, NeedsReview, Recorded, Unchanged};
use syncengine_application::{
    ItemResult, Job, JobId, JobItem, JobStore, ReviewCause, StatementHistory, StoreProblem,
};

#[test]
fn a_job_keeps_every_outcome_after_a_restart() {
    let state = State::new();
    let mut store = state.open();
    let causes = BTreeSet::from([ReviewCause::PdfMissing, ReviewCause::CurrencyDiffers]);
    let march = statement(key("1234", 3), vec![cafe()]);
    let id = store.start_job(&[1, 2, 3, 4, 5].map(sources)).unwrap();
    let results = [
        ItemResult::New(march.clone()),
        ItemResult::NeedsReview(causes.clone()),
        correction(march, &[0]),
        ItemResult::Unchanged(key("1234", 3)),
    ];
    for (position, result) in results.iter().enumerate() {
        store.finish_item(&id, position, result).unwrap();
    }

    let outcomes = [
        Some(Recorded(key("1234", 3))),
        Some(NeedsReview(causes)),
        Some(Corrected(key("1234", 3))),
        Some(Unchanged(key("1234", 3))),
        None,
    ];
    let items = (1..).zip(outcomes).map(|(number, outcome)| JobItem {
        sources: sources(number),
        outcome,
    });
    assert_eq!(
        state.open().job(&id).unwrap(),
        Some(Job {
            id,
            items: items.collect()
        })
    );
}

#[test]
fn the_latest_job_is_the_one_started_last() {
    let state = State::new();
    let mut store = state.open();
    assert_eq!(store.latest_job().unwrap(), None);

    let first = store.start_job(&[sources(1)]).unwrap();
    let second = store.start_job(&[]).unwrap();

    assert_ne!(first, second);
    assert_eq!(store.latest_job().unwrap().unwrap().id, second);
    assert_eq!(store.job(&first).unwrap().unwrap().items.len(), 1);
}

#[test]
fn an_unknown_job_is_not_found() {
    let id = JobId::parse("0123456789abcdef0123456789abcdef").unwrap();

    assert_eq!(State::new().open().job(&id).unwrap(), None);
}

#[test]
fn a_statement_is_only_recorded_together_with_its_item() {
    let state = State::new();
    let mut store = state.open();
    let march = ItemResult::New(statement(key("1234", 3), vec![cafe()]));
    let job = store.start_job(&[sources(1)]).unwrap();
    let unknown = JobId::parse("0123456789abcdef0123456789abcdef").unwrap();

    for (job, position) in [(&job, 1), (&unknown, 0)] {
        assert_eq!(
            store.finish_item(job, position, &march).unwrap_err(),
            StoreProblem::ChangedMeanwhile
        );
    }

    assert_eq!(store.statements().unwrap(), []);
    assert_eq!(state.count("transaction_revisions"), 0);
}

#[test]
fn a_finished_item_stays_finished() {
    let state = State::new();
    let mut store = state.open();
    let review = ItemResult::NeedsReview(BTreeSet::from([ReviewCause::PdfMissing]));
    let job = finish(&mut store, &review).unwrap();

    let march = ItemResult::New(statement(key("1234", 3), vec![cafe()]));
    assert_eq!(
        store.finish_item(&job, 0, &march).unwrap_err(),
        StoreProblem::ChangedMeanwhile
    );

    assert_eq!(store.statements().unwrap(), []);
    assert_eq!(
        store.job(&job).unwrap().unwrap().items[0].outcome,
        Some(NeedsReview(BTreeSet::from([ReviewCause::PdfMissing])))
    );
}

#[test]
fn an_unchanged_statement_has_to_exist() {
    let state = State::new();
    let mut store = state.open();
    let unchanged = ItemResult::Unchanged(key("1234", 3));

    assert_eq!(
        finish(&mut store, &unchanged).unwrap_err(),
        StoreProblem::ChangedMeanwhile
    );
    record(&mut store, &statement(key("1234", 3), vec![refund()]));

    assert!(finish(&mut store, &unchanged).is_ok());
}

#[test]
fn a_changed_database_is_reported_as_damaged() {
    for change in [
        "UPDATE job_item_causes SET cause = 'approved'",
        "UPDATE jobs SET id = 'short'",
    ] {
        let state = State::new();
        let review = ItemResult::NeedsReview(BTreeSet::from([ReviewCause::PdfMissing]));
        finish(&mut state.open(), &review).unwrap();
        state.raw().execute(change, []).unwrap();

        assert_eq!(
            state.open().latest_job().unwrap_err(),
            StoreProblem::Damaged,
            "{change}"
        );
    }
}
