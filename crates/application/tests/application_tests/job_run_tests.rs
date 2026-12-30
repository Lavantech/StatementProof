use std::collections::BTreeSet;
use std::ops::ControlFlow;

use statementproof_application::ItemOutcome::{Corrected, NeedsReview, Recorded, Unchanged};
use statementproof_application::{
    ConfirmedFacts, Evidence, ItemOutcome, ItemResult, JobId, JobProblem, JobProgress, JobStore,
    OwnerDecision, ReviewCause, StatementEvidence, StatementGroup, StatementIntake, StoreProblem,
    run_job, start_job,
};
use statementproof_domain::{ExtractionPlan, ReviewReason};

use crate::groups::{CSV_ALONE, PAIR, confirmed, csv_alone, intake, key, of_account, pair};
use crate::in_memory_store::{InMemoryStore, JOB};
use crate::scripted_ai::{WITHOUT_AI, printed_pages};

fn run(
    store: &mut InMemoryStore,
    id: &JobId,
    intake: &StatementIntake,
) -> Result<ControlFlow<()>, JobProblem> {
    run_job(id, intake, &WITHOUT_AI, store, &mut |_| {
        ControlFlow::Continue(())
    })
}

fn process(store: &mut InMemoryStore, groups: Vec<StatementGroup>) -> Vec<ItemOutcome> {
    let intake = intake(groups);
    let id = start_job(&intake, store).unwrap();
    assert_eq!(run(store, &id, &intake), Ok(ControlFlow::Continue(())));
    outcomes(store).into_iter().flatten().collect()
}

fn outcomes(store: &InMemoryStore) -> Vec<Option<ItemOutcome>> {
    let job = store.job.clone().unwrap();
    job.items.into_iter().map(|item| item.outcome).collect()
}

fn review(cause: ReviewCause) -> ItemOutcome {
    NeedsReview(BTreeSet::from([cause]))
}

#[test]
fn a_statement_is_recorded_once_and_corrected_later() {
    let mut store = InMemoryStore::default();
    let cafe = |name| vec![pair([1, 2], name, |_| {})];

    assert_eq!(process(&mut store, cafe("CAFE")), [Recorded(key("1234"))]);
    assert_eq!(process(&mut store, cafe("CAFE")), [Unchanged(key("1234"))]);
    assert_eq!(
        process(&mut store, cafe("CAFE NORTH")),
        [Corrected(key("1234"))]
    );
    assert_eq!(store.recorded.len(), 1);
    assert_eq!(store.recorded[0].revision.revision, 2);
}

#[test]
fn a_blocked_statement_does_not_stop_the_next_one() {
    let without_balance = |evidence: &mut StatementEvidence| {
        evidence.closing_balance = Evidence::NotFound;
    };
    let mut store = InMemoryStore::default();

    let outcomes = process(
        &mut store,
        vec![
            pair([1, 2], "CAFE", without_balance),
            pair([3, 4], "CAFE", of_account("9876")),
        ],
    );

    assert_eq!(
        outcomes,
        [
            review(ReviewCause::ClosingBalanceNotFound),
            Recorded(key("9876"))
        ]
    );
}

#[test]
fn a_group_that_cannot_be_verified_goes_to_review_with_its_cause() {
    let planned = |plan| StatementGroup {
        plan,
        ..pair([1, 2], "CAFE", |evidence| {
            evidence.text = printed_pages(&["5 CAFE 450"]);
        })
    };
    let mut without_pdf = planned(PAIR);
    without_pdf.sources.truncate(1);

    for (group, cause) in [
        (planned(CSV_ALONE), ReviewCause::PdfMissing),
        (planned(ExtractionPlan::PdfOnly), ReviewCause::AiNeeded),
        (
            planned(ExtractionPlan::Review(ReviewReason::AmbiguousSources)),
            ReviewCause::SourcesAmbiguous,
        ),
        (without_pdf, ReviewCause::SourceUnreadable),
    ] {
        let mut store = InMemoryStore::default();
        assert_eq!(process(&mut store, vec![group]), [review(cause)]);
        assert_eq!(store.recorded, []);
    }
}

#[test]
fn a_conflict_with_the_history_goes_to_review() {
    let mut store = InMemoryStore::default();
    process(&mut store, vec![pair([1, 2], "CAFE", |_| {})]);
    store.recorded[0].details = None;

    assert_eq!(
        process(&mut store, vec![pair([1, 2], "CAFE", |_| {})]),
        [review(ReviewCause::DetailsForgotten)]
    );
}

#[test]
fn a_job_covers_only_the_statements_it_started_with() {
    let january = || pair([1, 2], "CAFE", of_account("1111"));
    let february = || pair([3, 4], "CAFE", of_account("2222"));
    let mut store = InMemoryStore::default();
    start_job(&intake(vec![january(), february()]), &mut store).unwrap();
    let job = store.job.unwrap();

    assert!(job.covers(&intake(vec![february(), january()])));
    assert!(job.covers(&intake(vec![january()])));
    let replaced = pair([3, 5], "CAFE", of_account("2222"));
    assert!(!job.covers(&intake(vec![january(), replaced])));
}

#[test]
fn a_job_that_stopped_continues_with_the_first_unfinished_statement() {
    let accounts = ["1111", "2222", "3333"];
    let groups = (1..).step_by(2).zip(accounts);
    let intake = intake(
        groups
            .map(|(number, digits)| pair([number, number + 1], "CAFE", of_account(digits)))
            .collect(),
    );
    let mut store = InMemoryStore {
        fails_at: Some(1),
        ..InMemoryStore::default()
    };
    let id = start_job(&intake, &mut store).unwrap();

    assert_eq!(
        run(&mut store, &id, &intake),
        Err(JobProblem::Store(StoreProblem::Unavailable))
    );
    assert_eq!(outcomes(&store), [Some(Recorded(key("1111"))), None, None]);

    store.fails_at = None;
    let mut seen = Vec::new();
    let finished = run_job(&id, &intake, &WITHOUT_AI, &mut store, &mut |progress| {
        seen.push(progress);
        ControlFlow::Continue(())
    });

    assert_eq!(finished, Ok(ControlFlow::Continue(())));
    assert_eq!(
        seen,
        [2, 3].map(|finished| JobProgress { finished, total: 3 })
    );
    assert_eq!(
        outcomes(&store),
        accounts.map(|digits| Some(Recorded(key(digits))))
    );
}

#[test]
fn a_job_goes_on_when_another_program_finished_one_of_its_statements() {
    let intake = intake(vec![
        pair([1, 2], "CAFE", of_account("1111")),
        pair([3, 4], "CAFE", of_account("2222")),
    ]);
    let theirs = ItemResult::NeedsReview(BTreeSet::from([ReviewCause::PdfMissing]));
    let mut store = InMemoryStore {
        other_program: Some(Box::new(move |store, position| {
            let id = store.job.as_ref().unwrap().id.clone();
            store.finish_item(&id, position, &theirs).unwrap();
        })),
        ..InMemoryStore::default()
    };
    let id = start_job(&intake, &mut store).unwrap();

    assert_eq!(run(&mut store, &id, &intake), Ok(ControlFlow::Continue(())));

    assert_eq!(
        outcomes(&store),
        [
            Some(review(ReviewCause::PdfMissing)),
            Some(Recorded(key("2222")))
        ]
    );
}

#[test]
fn a_statement_that_another_job_recorded_meanwhile_is_looked_at_again() {
    let cafe = || vec![pair([1, 2], "CAFE", |_| {})];
    let mut theirs = InMemoryStore::default();
    process(&mut theirs, cafe());
    let mut store = InMemoryStore {
        other_program: Some(Box::new(|store, _| store.recorded = theirs.recorded)),
        ..InMemoryStore::default()
    };

    assert_eq!(process(&mut store, cafe()), [Unchanged(key("1234"))]);
    assert_eq!(store.recorded[0].revision.revision, 1);
}

#[test]
fn a_job_can_be_stopped_between_two_statements() {
    let intake = intake(vec![
        pair([1, 2], "CAFE", of_account("1111")),
        pair([3, 4], "CAFE", of_account("2222")),
    ]);
    let mut store = InMemoryStore::default();
    let id = start_job(&intake, &mut store).unwrap();

    let stopped = run_job(&id, &intake, &WITHOUT_AI, &mut store, &mut |_| {
        ControlFlow::Break(())
    });

    assert_eq!(stopped, Ok(ControlFlow::Break(())));
    assert_eq!(outcomes(&store), [Some(Recorded(key("1111"))), None]);
}

#[test]
fn a_file_that_changed_during_an_interruption_goes_to_review() {
    let before = intake(vec![pair([1, 2], "CAFE", |_| {})]);
    let after = intake(vec![pair([1, 9], "CAFE", |_| {})]);
    let mut store = InMemoryStore::default();
    let id = start_job(&before, &mut store).unwrap();

    run(&mut store, &id, &after)
        .unwrap()
        .continue_value()
        .unwrap();

    assert_eq!(
        outcomes(&store),
        [Some(review(ReviewCause::SourcesChanged))]
    );
}

#[test]
fn an_unknown_job_is_refused() {
    let id = JobId::parse(JOB).unwrap();

    assert_eq!(
        run(&mut InMemoryStore::default(), &id, &intake(Vec::new())),
        Err(JobProblem::UnknownJob)
    );
}

#[test]
fn a_statement_the_owner_completed_is_recorded() {
    let mut store = InMemoryStore::default();
    assert_eq!(
        process(&mut store, vec![csv_alone(1)]),
        [review(ReviewCause::PdfMissing)]
    );

    store.decisions = vec![OwnerDecision {
        sources: csv_alone(1).source_set(),
        revision: 1,
        csv: ConfirmedFacts::default(),
        statement: confirmed(),
    }];

    assert_eq!(
        process(&mut store, vec![csv_alone(1), csv_alone(2)]),
        [Recorded(key("1234")), review(ReviewCause::PdfMissing)]
    );
}
