use std::collections::BTreeSet;
use std::ops::ControlFlow;

use statementproof_application::AiProblem::{AnswerUnusable, Refused, Unavailable};
use statementproof_application::StatementField::{
    self, Amount, Currency, Debit, Description, PostingDate, TransactionId,
};
use statementproof_application::{
    AssessmentRules, ConfirmedColumns, ConfirmedFacts, DecisionProblem, ExportBlocker, Finding,
    ItemOutcome, ItemResult, MatchedColumn, NeededColumn, OwnerDecision, OwnerDecisions,
    PrintedColumn, ReviewCause, ReviewItem, RowProblem, SourceContent, SourceSet, StatementGroup,
    StatementProblem, UnknownColumns, decide, review_statements, run_job, start_job,
    take_back_csv_answers,
};
use statementproof_domain::{ExtractionPlan, Fingerprint, ReviewReason};
use strum::IntoEnumIterator;

use crate::groups::{csv_alone, intake, key, of_account, pair, source};
use crate::in_memory_store::InMemoryStore;
use crate::scripted_ai::{MatchAnswer, ScriptedAi, WITHOUT_AI};

const NAMES: [&str; 4] = ["Datum", "Tekst", "Bedrag", "Saldo"];

fn unknown_columns(known: [Option<StatementField>; 4]) -> UnknownColumns {
    let columns = NAMES
        .iter()
        .zip(known)
        .map(|(name, known_as)| PrintedColumn {
            name: (*name).to_owned(),
            example: "SYNTHETIC".to_owned(),
            known_as,
        });
    UnknownColumns {
        columns: columns.collect(),
        missing: vec![NeededColumn::Amount],
    }
}

fn knowing(fingerprint: u8, known: [Option<StatementField>; 4]) -> StatementGroup {
    let problem = StatementProblem::UnknownColumns(unknown_columns(known));
    StatementGroup {
        plan: ExtractionPlan::Review(ReviewReason::UnreadableSource),
        sources: vec![source(fingerprint, SourceContent::Csv(Err(problem)))],
    }
}

fn unknown_csv(fingerprint: u8) -> StatementGroup {
    knowing(fingerprint, [None; 4])
}

fn right() -> MatchAnswer {
    Ok(vec![
        Some(PostingDate),
        Some(Description),
        Some(Amount),
        None,
    ])
}

fn process(
    store: &mut InMemoryStore,
    rules: &AssessmentRules<'_>,
    groups: &[StatementGroup],
) -> Vec<ItemOutcome> {
    let intake = intake(groups.to_vec());
    let id = start_job(&intake, store).unwrap();
    let mut go_on = |_| ControlFlow::Continue(());
    let finished = run_job(&id, &intake, rules, store, &mut go_on);
    assert_eq!(finished, Ok(ControlFlow::Continue(())));
    let items = store.job.clone().unwrap().items;
    items
        .into_iter()
        .map(|item| item.outcome.unwrap())
        .collect()
}

fn waits_for(more: &[ReviewCause]) -> BTreeSet<ReviewCause> {
    let mut causes = BTreeSet::from([ReviewCause::ColumnsUnknown]);
    causes.extend(more);
    causes
}

fn show(store: &InMemoryStore, rules: &AssessmentRules<'_>, group: StatementGroup) -> ReviewItem {
    review_statements(intake(vec![group]), rules, store)
        .unwrap()
        .items
        .remove(0)
}

fn matched_by_the_owner(fingerprint: u8, names: [&str; 4]) -> OwnerDecision {
    let columns = names
        .iter()
        .zip(right().unwrap())
        .map(|(name, field)| MatchedColumn {
            name: (*name).to_owned(),
            field,
        });
    let sources = SourceSet::from([Fingerprint::from_sha256([fingerprint; 32])]);
    OwnerDecision {
        csv: ConfirmedFacts {
            columns: Some(ConfirmedColumns::Matched(columns.collect())),
            ..ConfirmedFacts::default()
        },
        ..OwnerDecisions::default().next(&sources)
    }
}

fn deciding(decision: &OwnerDecision, after: StatementGroup) -> Result<(), DecisionProblem> {
    let mut store = InMemoryStore::default();
    let decided = decide(
        decision,
        |_| Ok(intake(vec![after])),
        &WITHOUT_AI,
        &mut store,
    );
    assert_eq!(store.decisions.len(), usize::from(decided.is_ok()));
    decided
}

#[test]
fn without_ai_the_owner_matches_the_columns() {
    let item = show(&InMemoryStore::default(), &WITHOUT_AI, unknown_csv(1));

    assert_eq!(
        item.assessment.result,
        ItemResult::NeedsReview(waits_for(&[]))
    );
    assert_eq!(item.assessment.suggested_columns, [None; 4]);
    assert!(!item.has_csv_answers);
}

#[test]
fn ai_proposes_a_match_from_the_names_alone_and_never_confirms_it() {
    let group = [unknown_csv(1)];
    let ai = ScriptedAi::matching([right()]);
    let mut store = InMemoryStore::default();
    let before = show(&store, &ai.rules(), unknown_csv(1));
    assert_eq!(
        before.assessment.result,
        ItemResult::NeedsReview(waits_for(&[ReviewCause::AiReadingUnfinished]))
    );

    let first = process(&mut store, &ai.rules(), &group);
    let second = process(&mut store, &ai.rules(), &group);

    let waiting = [ItemOutcome::NeedsReview(waits_for(&[]))];
    assert_eq!(first, waiting);
    assert_eq!(second, waiting);
    assert_eq!(ai.asked_names(), [NAMES.map(str::to_owned)]);
    assert_eq!(store.decisions, []);
    let item = show(&store, &ai.rules(), unknown_csv(1));
    assert_eq!(item.assessment.suggested_columns, right().unwrap());
}

#[test]
fn files_with_the_same_names_are_asked_about_once() {
    let ai = ScriptedAi::matching([right()]);
    let mut store = InMemoryStore::default();

    let outcomes = process(&mut store, &ai.rules(), &[unknown_csv(1), unknown_csv(2)]);

    let waiting = ItemOutcome::NeedsReview(waits_for(&[]));
    assert_eq!(outcomes, [waiting.clone(), waiting]);
    assert_eq!(ai.asked_names().len(), 1);
}

#[test]
fn a_known_name_fills_what_the_ai_left_open() {
    let known = [Some(PostingDate), None, Some(Debit), Some(Currency)];
    let ai = ScriptedAi::matching([Ok(vec![None, Some(PostingDate), Some(Amount), None])]);
    let mut store = InMemoryStore::default();
    let before = show(&store, &WITHOUT_AI, knowing(1, known));
    assert_eq!(before.assessment.suggested_columns, known);

    process(&mut store, &ai.rules(), &[knowing(1, known)]);

    let item = show(&store, &ai.rules(), knowing(1, known));
    assert_eq!(
        item.assessment.suggested_columns,
        [None, Some(PostingDate), Some(Amount), Some(Currency)]
    );
}

#[test]
fn an_answer_that_is_not_a_match_is_asked_once_more() {
    let wrong = [
        vec![Some(PostingDate), Some(Description), Some(Amount)],
        vec![Some(Amount), Some(Description), Some(Amount), None],
        vec![Some(PostingDate), Some(TransactionId), Some(Amount), None],
    ];
    for wrong in wrong {
        let ai = ScriptedAi::matching([Ok(wrong.clone()), Ok(wrong.clone())]);
        assert_eq!(
            process(
                &mut InMemoryStore::default(),
                &ai.rules(),
                &[unknown_csv(1)]
            ),
            [ItemOutcome::NeedsReview(waits_for(&[
                ReviewCause::AiAnswerUnusable
            ]))]
        );

        let ai = ScriptedAi::matching([Ok(wrong), right()]);
        assert_eq!(
            process(
                &mut InMemoryStore::default(),
                &ai.rules(),
                &[unknown_csv(1)]
            ),
            [ItemOutcome::NeedsReview(waits_for(&[]))]
        );
    }
}

#[test]
fn a_problem_of_the_ai_leaves_the_match_to_the_owner() {
    for (problem, cause) in [
        (Unavailable, ReviewCause::AiUnavailable),
        (Refused, ReviewCause::AiRefused),
    ] {
        let ai = ScriptedAi::matching([Err(problem)]);
        let mut store = InMemoryStore::default();
        let groups = [
            unknown_csv(1),
            unknown_csv(2),
            pair([3, 4], "CAFE", of_account("5555")),
        ];

        let outcomes = process(&mut store, &ai.rules(), &groups);

        let waiting = ItemOutcome::NeedsReview(waits_for(&[cause]));
        assert_eq!(
            outcomes,
            [waiting.clone(), waiting, ItemOutcome::Recorded(key("5555"))]
        );
        assert_eq!(ai.asked_names().len(), 1);
        let item = show(&store, &ai.rules(), unknown_csv(1));
        assert_eq!(
            item.assessment.result,
            ItemResult::NeedsReview(waits_for(&[cause]))
        );
    }
    let ai = ScriptedAi::matching([Err(AnswerUnusable), Err(AnswerUnusable), right()]);
    let mut store = InMemoryStore::default();
    let outcomes = process(&mut store, &ai.rules(), &[unknown_csv(1), unknown_csv(2)]);
    assert_eq!(outcomes[1], ItemOutcome::NeedsReview(waits_for(&[])));
}

#[test]
fn a_confirmed_match_is_suggested_for_the_same_names_without_asking_ai() {
    let ai = ScriptedAi::matching([]);
    let mut store = InMemoryStore {
        decisions: vec![matched_by_the_owner(9, NAMES)],
        ..InMemoryStore::default()
    };
    store.matches.insert(
        NAMES.map(str::to_owned).to_vec(),
        vec![None, None, None, Some(Amount)],
    );

    process(&mut store, &ai.rules(), &[unknown_csv(1)]);

    let item = show(&store, &ai.rules(), unknown_csv(1));
    assert_eq!(item.assessment.suggested_columns, right().unwrap());
    assert_eq!(
        item.assessment.result,
        ItemResult::NeedsReview(waits_for(&[]))
    );

    let other_names = ["Datum", "Tekst", "Saldo", "Bedrag"];
    let store = InMemoryStore {
        decisions: vec![matched_by_the_owner(9, other_names)],
        ..InMemoryStore::default()
    };
    let item = show(&store, &WITHOUT_AI, unknown_csv(1));
    assert_eq!(item.assessment.suggested_columns, [None; 4]);
}

#[test]
fn a_column_the_owner_did_not_need_stays_unused_in_the_next_file() {
    let store = InMemoryStore {
        decisions: vec![matched_by_the_owner(9, NAMES)],
        ..InMemoryStore::default()
    };

    let item = show(
        &store,
        &WITHOUT_AI,
        knowing(1, [None, None, None, Some(TransactionId)]),
    );

    assert_eq!(item.assessment.suggested_columns, right().unwrap());
}

#[test]
fn the_latest_confirmed_match_is_suggested() {
    let mut other = matched_by_the_owner(1, NAMES);
    if let Some(ConfirmedColumns::Matched(columns)) = &mut other.csv.columns {
        columns[3].field = Some(TransactionId);
    }
    let first = matched_by_the_owner(9, NAMES);
    let with_id = vec![
        Some(PostingDate),
        Some(Description),
        Some(Amount),
        Some(TransactionId),
    ];

    for (decisions, latest) in [
        (vec![first.clone(), other.clone()], with_id),
        (vec![other, first], right().unwrap()),
    ] {
        let store = InMemoryStore {
            decisions,
            ..InMemoryStore::default()
        };
        let item = show(&store, &WITHOUT_AI, unknown_csv(2));
        assert_eq!(item.assessment.suggested_columns, latest);
    }
}

#[test]
fn a_match_is_kept_when_the_file_can_be_read_with_it() {
    let decision = matched_by_the_owner(1, NAMES);
    assert_eq!(deciding(&decision, csv_alone(1)), Ok(()));

    let assert_blocked = |after: StatementGroup, cause, blockers: &[ExportBlocker]| {
        let Err(DecisionProblem::StillBlocked(blocked)) = deciding(&decision, after.clone()) else {
            panic!("the decision was not refused");
        };
        assert_eq!(blocked.group, after);
        assert_eq!(
            blocked.assessment.result,
            ItemResult::NeedsReview(BTreeSet::from([cause]))
        );
        assert_eq!(blocked.assessment.blockers, blockers);
    };
    assert_blocked(unknown_csv(1), ReviewCause::ColumnsUnknown, &[]);
    let mut unreadable = csv_alone(1);
    if let SourceContent::Csv(Ok(statement)) = &mut unreadable.sources[0].content {
        statement.rows[0].outcome = Err(RowProblem::InvalidAmount);
    }
    assert_blocked(
        unreadable,
        ReviewCause::CsvRowUnread,
        &[ExportBlocker::Disagreement(Finding::UnreadRow { line: 2 })],
    );
}

#[test]
fn answers_about_a_csv_can_be_taken_back_until_it_is_right() {
    let wrong = || {
        pair([1, 2], "CAFE", |evidence| {
            evidence.closing_balance = statementproof_application::Evidence::NotFound;
        })
    };
    let answered = matched_by_the_owner(1, NAMES);
    let store = || InMemoryStore {
        decisions: vec![answered.clone()],
        ..InMemoryStore::default()
    };
    let take_back = |store: &mut InMemoryStore, sources: &SourceSet, group: StatementGroup| {
        take_back_csv_answers(sources, &intake(vec![group]), &WITHOUT_AI, store).unwrap();
        store.decisions.len()
    };
    let sources = wrong().source_set();
    assert!(show(&store(), &WITHOUT_AI, wrong()).has_csv_answers);

    let right_pair = pair([1, 2], "CAFE", |_| {});
    assert_eq!(take_back(&mut store(), &sources, right_pair), 1);
    let elsewhere = SourceSet::from([Fingerprint::from_sha256([1; 32])]);
    assert_eq!(take_back(&mut store(), &elsewhere, wrong()), 1);

    let mut store = store();
    assert_eq!(take_back(&mut store, &sources, wrong()), 2);
    assert_eq!(store.decisions[1].revision, 2);
    assert_eq!(store.decisions[1].csv, ConfirmedFacts::default());
    assert!(!show(&store, &WITHOUT_AI, wrong()).has_csv_answers);
    assert_eq!(take_back(&mut store, &sources, wrong()), 2);
}

#[test]
fn every_field_is_found_by_its_code() {
    for field in StatementField::iter() {
        assert_eq!(StatementField::from_code(field.code()), Some(field));
    }
    assert_eq!(PostingDate.code(), "posting_date");
    assert_eq!(StatementField::from_code("balance"), None);
}

#[test]
fn names_and_examples_stay_out_of_debug_output() {
    let unknown = unknown_columns([None, Some(Description), None, None]);

    assert_eq!(
        format!("{unknown:?}"),
        "UnknownColumns { missing: [Amount], .. }"
    );
    assert_eq!(
        format!("{:?}", unknown.columns[1]),
        "PrintedColumn { known_as: Some(Description), .. }"
    );
}
