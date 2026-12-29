use std::collections::BTreeSet;
use std::ops::ControlFlow;

use syncengine_application::AiProblem::{AnswerUnusable, Refused, Unavailable};
use syncengine_application::{
    AssessmentRules, Candidate, ConfirmedStatement, Evidence, ItemOutcome, ItemResult,
    PrintedDates, ProposalStore, ReviewCause, StatementEntry, StatementEvidence, StatementGroup,
    assess_group, discard_wrong_reading, review_statements, run_job, start_job,
};
use syncengine_domain::{Currency, ExtractionPlan};

use crate::agreeing_pair::march;
use crate::groups::{intake, key, of_account, pair};
use crate::in_memory_store::InMemoryStore;
use crate::scripted_ai::{Answer, ScriptedAi, WITHOUT_AI, printed_pages, proposed};

const PAGE: &str = "Purchases\n5  CAFE NORTH  450";
const EMPTY_PAGE: &str = "Total  450";

fn pdf_alone(
    fingerprint: u8,
    pages: &[&str],
    change: impl Fn(&mut StatementEvidence),
) -> StatementGroup {
    let mut group = pair([0, fingerprint], "CAFE", |evidence| {
        evidence.text = printed_pages(pages);
        change(evidence);
    });
    group.sources.remove(0);
    group.plan = ExtractionPlan::PdfOnly;
    group
}

fn right_answer() -> Answer {
    Ok(vec![proposed(2, ["5", "CAFE NORTH", "450"])])
}

fn process(
    store: &mut InMemoryStore,
    rules: &AssessmentRules<'_>,
    groups: &[StatementGroup],
) -> Vec<ItemOutcome> {
    let intake = intake(groups.to_vec());
    let id = start_job(&intake, store).unwrap();
    let finished = run_job(&id, &intake, rules, store, &mut |_| {
        ControlFlow::Continue(())
    });
    assert_eq!(finished, Ok(ControlFlow::Continue(())));
    let items = store.job.clone().unwrap().items;
    items
        .into_iter()
        .map(|item| item.outcome.unwrap())
        .collect()
}

fn process_once(group: &StatementGroup, answers: impl IntoIterator<Item = Answer>) -> ItemOutcome {
    let ai = ScriptedAi::answering(answers);
    let mut store = InMemoryStore::default();
    process(&mut store, &ai.rules(), std::slice::from_ref(group)).remove(0)
}

fn review(causes: impl IntoIterator<Item = ReviewCause>) -> ItemOutcome {
    ItemOutcome::NeedsReview(causes.into_iter().collect())
}

fn causes_shown(
    store: &InMemoryStore,
    rules: &AssessmentRules<'_>,
    group: StatementGroup,
) -> BTreeSet<ReviewCause> {
    let items = review_statements(intake(vec![group]), rules, store).unwrap();
    match &items[0].assessment.result {
        ItemResult::NeedsReview(causes) => causes.clone(),
        _ => BTreeSet::new(),
    }
}

#[test]
fn a_pdf_alone_is_read_once_and_recorded() {
    let group = [pdf_alone(1, &[PAGE], |_| {})];
    let ai = ScriptedAi::answering([right_answer()]);
    let mut store = InMemoryStore::default();

    let first = process(&mut store, &ai.rules(), &group);
    let second = process(&mut store, &ai.rules(), &group);

    assert_eq!(first, [ItemOutcome::Recorded(key("1234"))]);
    assert_eq!(second, [ItemOutcome::Unchanged(key("1234"))]);
    assert_eq!(ai.asked(), [1]);
    let recorded = store.recorded[0].details.as_ref().unwrap();
    let transactions = &recorded.statement.contents().transactions;
    assert_eq!(transactions.len(), 1);
    assert_eq!(transactions[0].description, "CAFE NORTH");
    assert_eq!(transactions[0].amount.cents(), -450);
    assert_eq!(transactions[0].bank_id, None);
}

#[test]
fn a_csv_with_its_pdf_is_never_sent_to_ai() {
    let ai = ScriptedAi::answering([]);
    let group = pair([1, 2], "CAFE", |evidence| {
        evidence.text = printed_pages(&[PAGE]);
    });

    let outcomes = process(&mut InMemoryStore::default(), &ai.rules(), &[group]);

    assert_eq!(outcomes, [ItemOutcome::Recorded(key("1234"))]);
    assert_eq!(ai.asked(), []);
}

#[test]
fn an_interrupted_reading_continues_with_the_missing_page() {
    let group = [pdf_alone(1, &[PAGE, EMPTY_PAGE], |_| {})];
    let ai = ScriptedAi::answering([right_answer(), Err(Unavailable), Ok(Vec::new())]);
    let mut store = InMemoryStore::default();

    let first = process(&mut store, &ai.rules(), &group);
    let second = process(&mut store, &ai.rules(), &group);

    assert_eq!(first, [review([ReviewCause::AiUnavailable])]);
    assert_eq!(second, [ItemOutcome::Recorded(key("1234"))]);
    assert_eq!(ai.asked(), [1, 2, 2]);
}

#[test]
fn an_answer_that_is_not_printed_on_the_page_is_never_used() {
    let printed = proposed(2, ["5", "CAFE NORTH", "450"]);
    let mut wrong_transaction_date = printed.clone();
    wrong_transaction_date.transaction_date = Some("4".to_owned());
    let mut backwards = printed.clone();
    backwards.last_line = 1;
    let wrong_answers = [
        vec![proposed(2, ["6", "CAFE NORTH", "450"])],
        vec![wrong_transaction_date],
        vec![proposed(2, ["5", "CAFE SOUTH", "450"])],
        vec![proposed(2, ["5", "CAFE", "4500"])],
        vec![proposed(2, ["5", "", "450"])],
        vec![proposed(1, ["5", "CAFE NORTH", "450"])],
        vec![backwards],
        vec![printed.clone(), printed],
    ];

    for wrong in wrong_answers {
        let group = pdf_alone(1, &[PAGE], |_| {});
        assert_eq!(
            process_once(&group, [Ok(wrong.clone()), Ok(wrong.clone())]),
            review([ReviewCause::AiAnswerUnusable])
        );
        assert_eq!(
            process_once(&group, [Ok(wrong), right_answer()]),
            ItemOutcome::Recorded(key("1234"))
        );
    }
}

#[test]
fn two_equal_transactions_on_one_line_range_are_both_read() {
    let group = pdf_alone(1, &["5  CAFE  225\n5  CAFE  225"], |evidence| {
        evidence.entries.clear();
    });
    let mut over_both_lines = proposed(1, ["5", "CAFE", "225"]);
    over_both_lines.last_line = 2;

    let outcome = process_once(&group, [Ok(vec![over_both_lines.clone(), over_both_lines])]);

    assert_eq!(outcome, ItemOutcome::Recorded(key("1234")));
}

#[test]
fn only_an_answer_that_cannot_be_used_is_asked_again() {
    let group = [pdf_alone(1, &[PAGE], |_| {})];
    for (problem, cause, tries) in [
        (Unavailable, ReviewCause::AiUnavailable, 1),
        (Refused, ReviewCause::AiRefused, 1),
        (AnswerUnusable, ReviewCause::AiAnswerUnusable, 2),
    ] {
        let ai = ScriptedAi::answering([Err(problem), Err(problem)]);

        let outcomes = process(&mut InMemoryStore::default(), &ai.rules(), &group);

        assert_eq!(outcomes, [review([cause])]);
        assert_eq!(ai.asked().len(), tries);
    }
}

#[test]
fn an_outage_is_not_asked_about_again_in_the_same_job() {
    let groups = [
        pdf_alone(1, &[PAGE], |_| {}),
        pdf_alone(2, &[PAGE], of_account("9876")),
        pair([3, 4], "CAFE", of_account("5555")),
    ];
    let ai = ScriptedAi::answering([Err(Unavailable)]);

    let outcomes = process(&mut InMemoryStore::default(), &ai.rules(), &groups);

    assert_eq!(
        outcomes,
        [
            review([ReviewCause::AiUnavailable]),
            review([ReviewCause::AiUnavailable]),
            ItemOutcome::Recorded(key("5555")),
        ]
    );
    assert_eq!(ai.asked(), [1]);
}

#[test]
fn an_unusable_answer_does_not_stop_the_next_pdf() {
    let groups = [
        pdf_alone(1, &[PAGE], |_| {}),
        pdf_alone(2, &[PAGE], of_account("9876")),
    ];
    let ai = ScriptedAi::answering([Err(AnswerUnusable), Err(AnswerUnusable), right_answer()]);

    let outcomes = process(&mut InMemoryStore::default(), &ai.rules(), &groups);

    assert_eq!(
        outcomes,
        [
            review([ReviewCause::AiAnswerUnusable]),
            ItemOutcome::Recorded(key("9876")),
        ]
    );
}

#[test]
fn a_transaction_the_ai_left_out_blocks_the_statement() {
    let group = pdf_alone(1, &[PAGE], |evidence| {
        evidence.entries = vec![StatementEntry {
            page: 1,
            line: 2,
            dates: PrintedDates::One(march(5)),
            printed_cents: 450,
        }];
    });

    assert_eq!(
        process_once(&group, [Ok(Vec::new())]),
        review([
            ReviewCause::PdfEntryNotReadByAi,
            ReviewCause::BalanceChangeDiffers
        ])
    );
}

#[test]
fn a_row_that_cannot_be_read_is_named_as_a_row_of_the_ai() {
    let group = pdf_alone(1, &["5  CAFE NORTH  450-"], |evidence| {
        evidence.entries.clear();
    });

    assert_eq!(
        process_once(&group, [Ok(vec![proposed(1, ["5", "CAFE NORTH", "450-"])])]),
        review([ReviewCause::AiRowUnread, ReviewCause::BalanceChangeDiffers])
    );
}

#[test]
fn a_pdf_without_a_currency_waits_for_the_owner_after_the_reading() {
    let candidate = |value| Candidate { value, page: 1 };
    for (evidence_of_currency, cause) in [
        (Evidence::NotFound, ReviewCause::CurrencyNotFound),
        (
            Evidence::Conflicting {
                candidates: vec![candidate(Currency::Cad), candidate(Currency::Usd)],
            },
            ReviewCause::CurrencyConflicting,
        ),
    ] {
        let group = pdf_alone(1, &[PAGE], |evidence| {
            evidence.currency = evidence_of_currency.clone();
        });
        let ai = ScriptedAi::answering([right_answer()]);
        let mut store = InMemoryStore::default();

        let outcomes = process(&mut store, &ai.rules(), std::slice::from_ref(&group));
        assert_eq!(outcomes, [review([cause])]);

        let answered = ConfirmedStatement {
            currency: Some(Currency::Cad),
            ..ConfirmedStatement::default()
        };
        let assessment = assess_group(&group, &answered, &ai.rules(), &store).unwrap();
        assert!(matches!(assessment.result, ItemResult::New(_)));
        assert_eq!(assessment.proposed.unwrap().rows.len(), 1);
        assert_eq!(ai.asked(), [1]);
    }
}

#[test]
fn a_statement_whose_details_were_forgotten_is_not_read_again() {
    let group = [pdf_alone(1, &[PAGE], |_| {})];
    let ai = ScriptedAi::answering([right_answer()]);
    let mut store = InMemoryStore::default();
    process(&mut store, &ai.rules(), &group);
    store.recorded[0].details = None;
    store.proposed.clear();

    let outcomes = process(&mut store, &ai.rules(), &group);

    assert_eq!(outcomes, [review([ReviewCause::DetailsForgotten])]);
    assert_eq!(ai.asked(), [1]);

    let another_account = [pdf_alone(1, &[PAGE], of_account("9876"))];
    assert_eq!(
        process(&mut store, &WITHOUT_AI, &another_account),
        [review([ReviewCause::AiNeeded])]
    );
}

#[test]
fn a_review_names_the_last_problem_with_the_ai() {
    let group = || pdf_alone(1, &[PAGE], |_| {});
    let ai = ScriptedAi::answering([Err(Refused)]);
    let mut store = InMemoryStore::default();
    let shown =
        |store: &InMemoryStore, rules: &AssessmentRules<'_>| causes_shown(store, rules, group());

    assert_eq!(
        shown(&store, &ai.rules()),
        BTreeSet::from([ReviewCause::AiReadingUnfinished])
    );
    assert_eq!(
        shown(&store, &WITHOUT_AI),
        BTreeSet::from([ReviewCause::AiNeeded])
    );

    process(&mut store, &ai.rules(), &[group()]);

    assert_eq!(
        shown(&store, &ai.rules()),
        BTreeSet::from([ReviewCause::AiRefused])
    );
    assert_eq!(
        shown(&store, &WITHOUT_AI),
        BTreeSet::from([ReviewCause::AiNeeded])
    );
    let another = pdf_alone(2, &[PAGE], |_| {});
    assert_eq!(
        causes_shown(&store, &ai.rules(), another),
        BTreeSet::from([ReviewCause::AiReadingUnfinished])
    );
}

#[test]
fn only_a_wrong_reading_of_the_named_pdf_is_discarded() {
    let wrong = || {
        pdf_alone(1, &[PAGE], |evidence| {
            evidence.closing_balance = Evidence::NotFound;
        })
    };
    let right = || pdf_alone(2, &[PAGE], of_account("9876"));
    let ai = ScriptedAi::answering([right_answer(), right_answer()]);
    let mut store = InMemoryStore::default();
    process(&mut store, &ai.rules(), &[wrong(), right()]);
    let kept = |store: &InMemoryStore| {
        [wrong(), right()].map(|group| {
            let pdf = group.sources[0].fingerprint;
            store.proposals(&pdf).unwrap().len()
        })
    };
    let intake = intake(vec![wrong(), right()]);

    for (group, rules) in [
        (right(), ai.rules()),
        (wrong(), WITHOUT_AI),
        (pair([1, 2], "CAFE", |_| {}), ai.rules()),
    ] {
        discard_wrong_reading(&group.source_set(), &intake, &rules, &mut store).unwrap();
        assert_eq!(kept(&store), [1, 1]);
    }

    discard_wrong_reading(&wrong().source_set(), &intake, &ai.rules(), &mut store).unwrap();
    assert_eq!(kept(&store), [0, 1]);
}

#[test]
fn a_csv_with_its_pdf_has_no_reading_to_discard() {
    let group = pair([1, 2], "CAFE", |evidence| {
        evidence.closing_balance = Evidence::NotFound;
    });
    let pdf = group.sources[1].fingerprint;
    let ai = ScriptedAi::answering([]);
    let mut store = InMemoryStore::default();
    store.record_proposals(&pdf, 1, &[]).unwrap();

    let sources = group.source_set();
    discard_wrong_reading(&sources, &intake(vec![group]), &ai.rules(), &mut store).unwrap();

    assert_eq!(store.proposals(&pdf).unwrap().len(), 1);
}

#[test]
fn a_proposal_and_a_page_stay_out_of_debug_output() {
    let text = printed_pages(&[PAGE]);

    assert_eq!(
        format!("{:?}", text.pages[0]),
        "PrintedPage { number: 1, .. }"
    );
    assert_eq!(
        format!("{:?}", proposed(2, ["5", "CAFE NORTH", "450"])),
        "ProposedTransaction { first_line: 2, last_line: 2, .. }"
    );
}
