use std::collections::BTreeSet;
use std::ops::ControlFlow;

use statementproof_application::ItemOutcome::{Corrected, NeedsReview, Recorded, Unchanged};
use statementproof_application::{
    AssessmentRules, Evidence, EvidenceProblem, ItemOutcome, ItemResult, JobId, JobProblem,
    JobProgress, JobStore, ReviewCause, StatementIntake, StatementPdf, StoreProblem, run_job,
    start_job,
};
use statementproof_domain::AmountOwed;

use crate::in_memory_store::{InMemoryStore, JOB};
use crate::pdfs::{
    CLOSING_CENTS, OPENING_CENTS, answered, intake, key, of_account, owing, pdf,
    without_closing_balance,
};
use crate::scripted_ai::{WITH_AI, WITHOUT_AI};

fn run(
    store: &mut InMemoryStore,
    id: &JobId,
    intake: &StatementIntake,
) -> Result<ControlFlow<()>, JobProblem> {
    run_job(id, intake, &WITH_AI, store, &mut |_| {
        ControlFlow::Continue(())
    })
}

fn process(store: &mut InMemoryStore, pdfs: Vec<StatementPdf>) -> Vec<ItemOutcome> {
    let intake = intake(pdfs);
    let id = start_job(&intake, store).unwrap();
    assert_eq!(run(store, &id, &intake), Ok(ControlFlow::Continue(())));
    outcomes(store).into_iter().flatten().collect()
}

fn outcomes(store: &InMemoryStore) -> Vec<Option<ItemOutcome>> {
    let job = store.job.clone().unwrap();
    job.items.into_iter().map(|item| item.outcome).collect()
}

fn found_on_page_one(cents: i64) -> Evidence<AmountOwed> {
    Evidence::Found {
        value: AmountOwed::from_cents(cents),
        page: 1,
    }
}

fn review(cause: ReviewCause) -> ItemOutcome {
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

    assert_eq!(process(&mut store, cafe(1)), [Recorded(key("1234"))]);
    assert_eq!(process(&mut store, cafe(2)), [Unchanged(key("1234"))]);
    assert_eq!(
        process(&mut store, vec![restated]),
        [Corrected(key("1234"))]
    );
    assert_eq!(store.recorded.len(), 1);
    assert_eq!(store.recorded[0].revision.revision, 2);
}

#[test]
fn a_blocked_statement_does_not_stop_the_next_one() {
    let mut store = InMemoryStore::default();
    let mut damaged = pdf(2, "CAFE", |_| {});
    damaged.evidence = Err(EvidenceProblem::Damaged);

    let outcomes = process(
        &mut store,
        vec![
            pdf(1, "CAFE", without_closing_balance),
            damaged,
            pdf(3, "CAFE", of_account("9876")),
        ],
    );

    assert_eq!(
        outcomes,
        [
            review(ReviewCause::ClosingBalanceNotFound),
            review(ReviewCause::PdfUnreadable),
            Recorded(key("9876"))
        ]
    );
}

#[test]
fn a_statement_waits_when_no_ai_model_is_set_up() {
    let intake = intake(vec![pdf(1, "CAFE", |_| {})]);
    let mut store = InMemoryStore::default();
    let id = start_job(&intake, &mut store).unwrap();

    let without_ai: &AssessmentRules<'_> = &WITHOUT_AI;
    let finished = run_job(&id, &intake, without_ai, &mut store, &mut |_| {
        ControlFlow::Continue(())
    });

    assert_eq!(finished, Ok(ControlFlow::Continue(())));
    assert_eq!(outcomes(&store), [Some(review(ReviewCause::AiNeeded))]);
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
fn a_job_covers_only_the_statements_it_started_with() {
    let january = || pdf(1, "CAFE", of_account("1111"));
    let february = || pdf(3, "CAFE", of_account("2222"));
    let mut store = InMemoryStore::default();
    start_job(&intake(vec![january(), february()]), &mut store).unwrap();
    let job = store.job.unwrap();

    assert!(job.covers(&intake(vec![february(), january()])));
    assert!(job.covers(&intake(vec![january()])));
    let replaced = pdf(5, "CAFE", of_account("2222"));
    assert!(!job.covers(&intake(vec![january(), replaced])));
}

#[test]
fn a_job_that_stopped_continues_with_the_first_unfinished_statement() {
    let accounts = ["1111", "2222", "3333"];
    let pdfs = (1..)
        .zip(accounts)
        .map(|(number, digits)| pdf(number, "CAFE", of_account(digits)));
    let intake = intake(pdfs.collect());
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
    let finished = run_job(&id, &intake, &WITH_AI, &mut store, &mut |progress| {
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
        pdf(1, "CAFE", of_account("1111")),
        pdf(3, "CAFE", of_account("2222")),
    ]);
    let theirs = ItemResult::NeedsReview(BTreeSet::from([ReviewCause::AiNeeded]));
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
            Some(review(ReviewCause::AiNeeded)),
            Some(Recorded(key("2222")))
        ]
    );
}

#[test]
fn a_statement_that_another_job_recorded_meanwhile_is_looked_at_again() {
    let cafe = || vec![pdf(1, "CAFE", |_| {})];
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
fn a_job_goes_on_when_its_statement_is_finished_while_it_looks_again() {
    let intake = intake(vec![pdf(1, "CAFE", |_| {})]);
    let theirs = ItemResult::NeedsReview(BTreeSet::from([ReviewCause::AiNeeded]));
    let mut store = InMemoryStore {
        other_program: Some(Box::new(move |store, _| {
            store.other_program = Some(Box::new(move |store, position| {
                let id = store.job.as_ref().unwrap().id.clone();
                store.finish_item(&id, position, &theirs).unwrap();
            }));
        })),
        ..InMemoryStore::default()
    };
    let id = start_job(&intake, &mut store).unwrap();

    assert_eq!(run(&mut store, &id, &intake), Ok(ControlFlow::Continue(())));

    assert_eq!(outcomes(&store), [Some(review(ReviewCause::AiNeeded))]);
}

#[test]
fn a_job_stops_when_the_workspace_changes_every_time_it_looks() {
    fn change(store: &mut InMemoryStore, _: usize) {
        store.other_program = Some(Box::new(change));
    }
    let intake = intake(vec![pdf(1, "CAFE", |_| {})]);
    let mut store = InMemoryStore {
        other_program: Some(Box::new(change)),
        ..InMemoryStore::default()
    };
    let id = start_job(&intake, &mut store).unwrap();

    assert_eq!(
        run(&mut store, &id, &intake),
        Err(JobProblem::Store(StoreProblem::ChangedMeanwhile))
    );
    assert_eq!(outcomes(&store), [None]);
}

#[test]
fn a_job_can_be_stopped_between_two_statements() {
    let intake = intake(vec![
        pdf(1, "CAFE", of_account("1111")),
        pdf(3, "CAFE", of_account("2222")),
    ]);
    let mut store = InMemoryStore::default();
    let id = start_job(&intake, &mut store).unwrap();

    let stopped = run_job(&id, &intake, &WITH_AI, &mut store, &mut |_| {
        ControlFlow::Break(())
    });

    assert_eq!(stopped, Ok(ControlFlow::Break(())));
    assert_eq!(outcomes(&store), [Some(Recorded(key("1111"))), None]);
}

#[test]
fn a_pdf_that_changed_during_an_interruption_goes_to_review() {
    let before = intake(vec![pdf(1, "CAFE", |_| {})]);
    let after = intake(vec![pdf(9, "CAFE", |_| {})]);
    let mut store = InMemoryStore::default();
    let id = start_job(&before, &mut store).unwrap();

    run(&mut store, &id, &after)
        .unwrap()
        .continue_value()
        .unwrap();

    assert_eq!(outcomes(&store), [Some(review(ReviewCause::PdfChanged))]);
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
    let incomplete = |number| pdf(number, "CAFE", without_closing_balance);
    let mut store = InMemoryStore::default();
    assert_eq!(
        process(&mut store, vec![incomplete(1)]),
        [review(ReviewCause::ClosingBalanceNotFound)]
    );

    store.decisions = vec![answered(&incomplete(1), owing(CLOSING_CENTS))];

    assert_eq!(
        process(&mut store, vec![incomplete(1)]),
        [Recorded(key("1234"))]
    );
}
