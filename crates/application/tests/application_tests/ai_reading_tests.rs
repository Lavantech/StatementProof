use std::collections::BTreeSet;
use std::ops::ControlFlow;

use statementproof_application::AiProblem::{AnswerUnusable, Refused, Unavailable};
use statementproof_application::{
    AssessmentRules, Candidate, ConfirmedStatement, Direction, Evidence, ItemOutcome, ItemResult,
    PrintedDates, ProposalStore, ProposedTransaction, ReviewCause, StatementEntry,
    StatementEvidence, StatementGroup, assess_group, discard_wrong_reading, review_statements,
    run_job, start_job,
};
use statementproof_domain::{AmountOwed, Currency, Date, ExtractionPlan, StatementPeriod};

use crate::agreeing_pair::march;
use crate::groups::{answered_with, intake, key, of_account, pair};
use crate::in_memory_store::InMemoryStore;
use crate::scripted_ai::{Answer, ScriptedAi, WITHOUT_AI, printed_pages, proposed};

const PAGE: &str = "Purchases\n4  5  CAFE NORTH  450";
const EMPTY_PAGE: &str = "Total  450";

fn pdf_alone(
    fingerprint: u8,
    pages: &[&str],
    change: impl Fn(&mut StatementEvidence),
) -> StatementGroup {
    let mut group = pair([0, fingerprint], "CAFE", |evidence| {
        evidence.text = printed_pages(pages);
        evidence.entries[0].dates = PrintedDates::Two(march(4), march(5));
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
    let review = review_statements(intake(vec![group]), rules, store).unwrap();
    match &review.items[0].assessment.result {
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
    let transactions = &recorded.contents().transactions;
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
    wrong_transaction_date.transaction_date = Some("3".to_owned());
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

fn over_lines(
    lines: [usize; 2],
    dates: [Option<&str>; 2],
    [description, amount]: [&str; 2],
) -> ProposedTransaction {
    let [transaction_date, posting_date] = dates.map(|date| date.map(str::to_owned));
    ProposedTransaction {
        last_line: lines[1],
        transaction_date,
        posting_date,
        ..proposed(lines[0], ["", description, amount])
    }
}

#[test]
fn two_equal_transactions_are_both_read_from_their_own_lines() {
    let page = "4  5  CAFE  225\n4  5  CAFE  225";
    let group = pdf_alone(1, &[page], |evidence| evidence.entries.clear());
    let line = |line| proposed(line, ["5", "CAFE", "225"]);

    let outcome = process_once(&group, [Ok(vec![line(2), line(1)])]);

    assert_eq!(outcome, ItemOutcome::Recorded(key("1234")));
}

#[test]
fn parts_of_different_transactions_are_never_put_together() {
    let page = "Statement\nTotal  450\n4  5\nCAFE\n200\n7  8\nSHOP\n250";
    let group = pdf_alone(1, &[page], |evidence| evidence.entries.clear());
    let read = |cafe, shop| process_once(&group, [Ok(vec![cafe, shop]), Ok(Vec::new())]);
    let cafe = |lines, texts| over_lines(lines, [Some("4"), Some("5")], texts);
    let shop = |lines, texts| over_lines(lines, [Some("7"), Some("8")], texts);
    let right_shop = || shop([6, 8], ["SHOP", "250"]);
    assert_eq!(
        read(cafe([3, 5], ["CAFE", "200"]), right_shop()),
        ItemOutcome::Recorded(key("1234"))
    );

    for (cafe, shop) in [
        (cafe([3, 8], ["SHOP", "200"]), shop([3, 8], ["CAFE", "250"])),
        (cafe([3, 8], ["CAFE", "250"]), shop([3, 8], ["SHOP", "200"])),
        (cafe([3, 6], ["CAFE", "200"]), right_shop()),
        (cafe([1, 5], ["Statement", "200"]), right_shop()),
    ] {
        assert_eq!(
            read(cafe, shop),
            review([ReviewCause::BalanceChangeDiffers])
        );
    }
}

#[test]
fn a_date_or_a_sign_the_page_prints_once_is_not_used_twice_or_left_out() {
    for (page, dates) in [
        ("5  CAFE  450", [Some("5"), Some("5")]),
        ("4  5  CAFE  450  CR", [Some("4"), Some("5")]),
        ("4  5  CAFE  450  -", [Some("4"), Some("5")]),
    ] {
        let group = pdf_alone(1, &[page], |evidence| evidence.entries.clear());
        let answer = || Ok(vec![over_lines([1, 1], dates, ["CAFE", "450"])]);

        assert_eq!(
            process_once(&group, [answer(), answer()]),
            review([ReviewCause::AiAnswerUnusable])
        );
    }
}

#[test]
fn a_posting_date_only_the_ai_names_does_not_count() {
    let printed = |dates| {
        move |evidence: &mut StatementEvidence| {
            evidence.entries[0].dates = dates;
        }
    };
    let one = PrintedDates::One(march(5));
    let two = PrintedDates::Two(march(4), march(5));
    for (page, on_the_pdf, dates, is_proven) in [
        ("5  CAFE  450", one, [None, Some("5")], false),
        ("5  CAFE  450  28", one, [Some("5"), Some("28")], false),
        ("4  5  CAFE  450", two, [None, Some("4")], false),
        ("4  5  CAFE  450", two, [None, Some("5")], true),
        (
            "4  5  CAFE  450",
            PrintedDates::Unclear,
            [None, Some("5")],
            false,
        ),
        (
            "4  5  CAFE  450",
            PrintedDates::Unclear,
            [Some("4"), Some("5")],
            true,
        ),
    ] {
        let group = pdf_alone(1, &[page], printed(on_the_pdf));

        let outcome = process_once(
            &group,
            [Ok(vec![over_lines([1, 1], dates, ["CAFE", "450"])])],
        );

        let expected = if is_proven {
            ItemOutcome::Recorded(key("1234"))
        } else {
            review([ReviewCause::PostingDateMissing])
        };
        assert_eq!(outcome, expected);
    }
}

#[test]
fn transactions_that_cancel_out_and_are_not_on_the_pdf_block_the_statement() {
    let page = format!("{PAGE}\n1  2  Opened  300\n1  2  Paid  300\n1  2  Fee  0");
    let mut paid = over_lines([4, 4], [Some("1"), Some("2")], ["Paid", "300"]);
    paid.direction = Direction::ReducesDebt;
    let opened = over_lines([3, 3], [Some("1"), Some("2")], ["Opened", "300"]);
    let free = over_lines([5, 5], [Some("1"), Some("2")], ["Fee", "0"]);
    let cafe = || proposed(2, ["5", "CAFE NORTH", "450"]);
    let group = pdf_alone(1, &[&page], |_| {});

    assert_eq!(
        process_once(&group, [Ok(vec![cafe(), opened, paid])]),
        review([ReviewCause::AiRowNotOnPdf])
    );
    assert_eq!(
        process_once(&group, [Ok(vec![cafe(), free])]),
        ItemOutcome::Recorded(key("1234"))
    );
}

#[test]
fn a_purchase_and_two_payments_that_cancel_it_block_the_statement() {
    let page = format!("{PAGE}\n1  2  Opened  300\n1  2  Paid  100\n1  2  Paid  200");
    let paid = |line, amount| ProposedTransaction {
        direction: Direction::ReducesDebt,
        ..over_lines([line, line], [Some("1"), Some("2")], ["Paid", amount])
    };
    let answer = vec![
        proposed(2, ["5", "CAFE NORTH", "450"]),
        over_lines([3, 3], [Some("1"), Some("2")], ["Opened", "300"]),
        paid(4, "100"),
        paid(5, "200"),
    ];

    assert_eq!(
        process_once(&pdf_alone(1, &[&page], |_| {}), [Ok(answer)]),
        review([ReviewCause::AiRowNotOnPdf])
    );
}

#[test]
fn a_statement_recorded_from_a_csv_is_not_read_by_ai_when_the_csv_is_gone() {
    let mut store = InMemoryStore::default();
    let with_csv = pair([1, 2], "CAFE", |evidence| {
        evidence.text = printed_pages(&[PAGE]);
    });
    process(&mut store, &WITHOUT_AI, &[with_csv]);
    let ai = ScriptedAi::answering([right_answer()]);

    for change in [
        (|_: &mut StatementEvidence| {}) as fn(&mut StatementEvidence),
        |evidence| evidence.closing_balance = Evidence::NotFound,
        |evidence| evidence.currency = Evidence::NotFound,
    ] {
        let outcomes = process(&mut store, &ai.rules(), &[pdf_alone(2, &[PAGE], change)]);
        assert_eq!(outcomes, [ItemOutcome::Unchanged(key("1234"))]);
    }
    assert_eq!(ai.asked(), []);

    let another_total = pdf_alone(3, &[PAGE], |evidence| {
        evidence.opening_balance = Evidence::Found {
            value: AmountOwed::from_cents(20_000),
            page: 1,
        };
    });
    process(&mut store, &ai.rules(), &[another_total]);
    assert_eq!(ai.asked(), [1]);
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
    let group = pdf_alone(1, &["4  5  CAFE NORTH  450-"], |evidence| {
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

        let currency = ConfirmedStatement {
            currency: Some(Currency::Cad),
            ..ConfirmedStatement::default()
        };
        let answered = answered_with(&[], &group, &currency);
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

    let in_dollars = |evidence: &mut StatementEvidence| {
        evidence.currency = Evidence::Found {
            value: Currency::Usd,
            page: 1,
        };
    };
    let next_month = |evidence: &mut StatementEvidence| {
        evidence.period = Evidence::Found {
            value: StatementPeriod::new(march(31), Date::new(2026, 4, 30).unwrap()).unwrap(),
            page: 1,
        };
    };
    for another_statement in [
        pdf_alone(1, &[PAGE], of_account("9876")),
        pdf_alone(1, &[PAGE], in_dollars),
        pdf_alone(1, &[PAGE], next_month),
    ] {
        assert_eq!(
            process(&mut store, &WITHOUT_AI, &[another_statement]),
            [review([ReviewCause::AiNeeded])]
        );
    }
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
        let sources = group.source_set();
        let is_discarded = discard_wrong_reading(&sources, &intake, &rules, &mut store);
        assert_eq!(is_discarded, Ok(false));
        assert_eq!(kept(&store), [1, 1]);
    }

    for (is_discarded, left) in [(true, [0, 1]), (false, [0, 1])] {
        let sources = wrong().source_set();
        let result = discard_wrong_reading(&sources, &intake, &ai.rules(), &mut store);
        assert_eq!(result, Ok(is_discarded));
        assert_eq!(kept(&store), left);
    }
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
