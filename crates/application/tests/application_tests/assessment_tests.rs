use std::collections::BTreeSet;

use statementproof_application::ExportBlocker::Disagreement;
use statementproof_application::MissingPostingDates::UseTransactionDates;
use statementproof_application::{
    Assessment, AssessmentRules, Candidate, ConfirmedStatement, Evidence, ExportBlocker, Finding,
    ItemResult, ReviewCause, SourceContent, StatementContents, StatementFact, StatementGroup,
    StoreProblem, assess_group,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, EntryDates, ExtractionPlan, ReviewReason, SourceFormat,
    StatementPeriod,
};

use crate::agreeing_pair::{Entry, agreeing_pair, march};
use crate::groups::{
    CLOSING_CENTS, OPENING_CENTS, PAIR, answered_with, confirmed, csv_alone, key, pair, source,
};
use crate::in_memory_store::InMemoryStore;
use crate::scripted_ai::{WITHOUT_AI, printed_pages};

fn assess(group: &StatementGroup, confirmed: &ConfirmedStatement) -> Assessment {
    let decisions = answered_with(&[], group, confirmed);
    assess_group(group, &decisions, &WITHOUT_AI, &InMemoryStore::default()).unwrap()
}

fn accepted(group: &StatementGroup, confirmed: &ConfirmedStatement) -> StatementContents {
    let ItemResult::New(statement) = assess(group, confirmed).result else {
        panic!("the statement was not accepted");
    };
    statement.contents().clone()
}

fn refused(blockers: Vec<ExportBlocker>, causes: &[ReviewCause]) -> Assessment {
    Assessment {
        result: ItemResult::NeedsReview(causes.iter().copied().collect()),
        blockers,
        proposed: None,
        suggested_columns: Vec::new(),
    }
}

fn with_closing_balance(cents: i64) -> ConfirmedStatement {
    ConfirmedStatement {
        closing_balance: Some(AmountOwed::from_cents(cents)),
        ..ConfirmedStatement::default()
    }
}

#[test]
fn a_csv_alone_is_verified_with_the_values_of_the_owner() {
    let contents = accepted(&csv_alone(1), &confirmed());

    assert_eq!(contents.key, key("1234"));
    assert_eq!(contents.opening_balance.cents(), OPENING_CENTS);
    assert_eq!(contents.closing_balance.cents(), CLOSING_CENTS);
    assert_eq!(contents.balance_date, march(31));
    assert_eq!(contents.transactions.len(), 1);
}

#[test]
fn values_of_the_owner_that_do_not_add_up_are_refused() {
    let wrong = ConfirmedStatement {
        closing_balance: Some(AmountOwed::from_cents(CLOSING_CENTS + 1)),
        ..confirmed()
    };

    assert_eq!(
        assess(&csv_alone(1), &wrong),
        refused(
            vec![Disagreement(Finding::BalanceChangeDiffers)],
            &[ReviewCause::BalanceChangeDiffers]
        )
    );
}

#[test]
fn every_value_the_owner_left_out_is_named() {
    assert_eq!(
        assess(&csv_alone(1), &with_closing_balance(CLOSING_CENTS)),
        refused(
            [
                StatementFact::Account,
                StatementFact::Period,
                StatementFact::OpeningBalance,
                StatementFact::BalanceDate,
            ]
            .map(|fact| Disagreement(Finding::NotFound(fact)))
            .into(),
            &[
                ReviewCause::AccountNotFound,
                ReviewCause::PeriodNotFound,
                ReviewCause::OpeningBalanceNotFound,
                ReviewCause::BalanceDateNotFound,
            ]
        )
    );
}

#[test]
fn a_currency_of_the_owner_must_match_the_csv() {
    let in_another_currency = ConfirmedStatement {
        currency: Some(Currency::Usd),
        ..confirmed()
    };

    assert_eq!(
        assess(&csv_alone(1), &in_another_currency).result,
        ItemResult::NeedsReview(BTreeSet::from([ReviewCause::CurrencyDiffers]))
    );
}

#[test]
fn a_gap_in_the_pdf_is_filled_and_checked() {
    let candidate = |cents| Candidate {
        value: AmountOwed::from_cents(cents),
        page: 1,
    };
    for gap in [
        Evidence::NotFound,
        Evidence::Conflicting {
            candidates: vec![candidate(CLOSING_CENTS), candidate(1)],
        },
    ] {
        let group = pair([1, 2], "CAFE", |evidence| {
            evidence.closing_balance = gap.clone();
        });

        let contents = accepted(&group, &with_closing_balance(CLOSING_CENTS));
        assert_eq!(contents.closing_balance.cents(), CLOSING_CENTS);
        assert_eq!(
            assess(&group, &with_closing_balance(1)).result,
            ItemResult::NeedsReview(BTreeSet::from([ReviewCause::BalanceChangeDiffers]))
        );
    }
}

#[test]
fn an_account_the_pdf_does_not_show_is_refused_when_it_shows_several() {
    let shown = |digits| Candidate {
        value: key(digits).account,
        page: 1,
    };
    let group = pair([1, 2], "CAFE", |evidence| {
        evidence.account = Evidence::Conflicting {
            candidates: vec![shown("1234"), shown("9876")],
        };
    });
    let choosing = |digits| ConfirmedStatement {
        account: Some(key(digits).account),
        ..ConfirmedStatement::default()
    };

    assert_eq!(accepted(&group, &choosing("9876")).key, key("9876"));
    assert_eq!(
        assess(&group, &choosing("1243")).result,
        ItemResult::NeedsReview(BTreeSet::from([ReviewCause::AccountConflicting]))
    );
}

#[test]
fn a_period_without_any_row_of_the_csv_is_refused() {
    let in_april = |day| Date::new(2026, 4, day).unwrap();
    let mistyped = ConfirmedStatement {
        period: StatementPeriod::new(in_april(1), in_april(30)),
        balance_date: Some(in_april(30)),
        closing_balance: Some(AmountOwed::from_cents(OPENING_CENTS)),
        ..confirmed()
    };

    assert_eq!(
        assess(&csv_alone(1), &mistyped),
        refused(
            vec![Disagreement(Finding::NoRowInPeriod)],
            &[ReviewCause::NoRowInPeriod]
        )
    );
    let mut empty = csv_alone(1);
    empty.sources[0].content = SourceContent::Csv(Ok(agreeing_pair(&[]).0));
    let in_canadian_dollars = ConfirmedStatement {
        currency: Some(Currency::Cad),
        ..mistyped
    };
    assert_eq!(accepted(&empty, &in_canadian_dollars).transactions.len(), 0);
}

#[test]
fn a_value_the_pdf_states_cannot_be_replaced() {
    let other = ConfirmedStatement {
        account: key("9876").account.into(),
        period: StatementPeriod::new(march(2), march(30)),
        opening_balance: Some(AmountOwed::from_cents(1)),
        closing_balance: Some(AmountOwed::from_cents(2)),
        balance_date: Some(march(30)),
        currency: Some(Currency::Usd),
        confirmations: BTreeSet::new(),
    };

    let contents = accepted(&pair([1, 2], "CAFE", |_| {}), &other);

    assert_eq!(contents.key, key("1234"));
    assert_eq!(contents.opening_balance.cents(), OPENING_CENTS);
    assert_eq!(contents.closing_balance.cents(), CLOSING_CENTS);
    assert_eq!(contents.balance_date, march(31));
}

#[test]
fn every_gap_in_a_pdf_can_be_filled() {
    let group = pair([1, 2], "CAFE", |evidence| {
        evidence.account = Evidence::NotFound;
        evidence.period = Evidence::NotFound;
        evidence.opening_balance = Evidence::NotFound;
        evidence.closing_balance = Evidence::NotFound;
        evidence.balance_date = Evidence::NotFound;
        evidence.currency = Evidence::NotFound;
    });
    let everything = ConfirmedStatement {
        currency: Some(Currency::Cad),
        ..confirmed()
    };

    assert_eq!(accepted(&group, &everything).key, key("1234"));
}

#[test]
fn a_transaction_that_differs_from_the_pdf_is_never_approved() {
    let group = pair([1, 2], "CAFE", |evidence| {
        evidence.entries.clear();
        evidence.closing_balance = Evidence::NotFound;
    });

    assert_eq!(
        assess(&group, &with_closing_balance(CLOSING_CENTS)),
        refused(
            vec![Disagreement(Finding::RowNotOnStatement { line: 2 })],
            &[ReviewCause::CsvRowNotOnPdf]
        )
    );
}

#[test]
fn a_pdf_alone_waits_for_ai_whatever_the_owner_confirmed() {
    for (plan, cause) in [
        (ExtractionPlan::PdfOnly, ReviewCause::AiNeeded),
        (
            ExtractionPlan::Review(ReviewReason::AmbiguousSources),
            ReviewCause::SourcesAmbiguous,
        ),
    ] {
        let group = StatementGroup {
            plan,
            ..pair([1, 2], "CAFE", |evidence| {
                evidence.text = printed_pages(&["5 CAFE 450"]);
            })
        };

        assert_eq!(assess(&group, &confirmed()), refused(Vec::new(), &[cause]));
    }
}

#[test]
fn a_pair_whose_pdf_cannot_be_read_stays_unreadable() {
    let mut group = csv_alone(1);
    group.plan = PAIR;
    group
        .sources
        .push(source(2, SourceContent::NoReader(SourceFormat::Pdf)));

    assert_eq!(
        assess(&group, &confirmed()),
        refused(Vec::new(), &[ReviewCause::SourceUnreadable])
    );
}

#[test]
fn rows_without_a_posting_date_count_by_the_day_they_were_made() {
    let february = |day| Date::new(2026, 2, day).unwrap();
    let dates = [
        EntryDates::Transacted(february(27)),
        EntryDates::Transacted(march(1)),
        EntryDates::Transacted(march(30)),
        EntryDates::Transacted(Date::new(2026, 4, 1).unwrap()),
    ];
    let (statement, _) = agreeing_pair(&dates.map(|dates| Entry {
        id: None,
        dates,
        description: "CAFE",
        cents: -225,
    }));
    let mut group = csv_alone(1);
    group.sources[0].content = SourceContent::Csv(Ok(statement));

    let assessment = assess_group(
        &group,
        &answered_with(&[], &group, &confirmed()),
        &AssessmentRules {
            missing_posting_dates: UseTransactionDates,
            ..WITHOUT_AI
        },
        &InMemoryStore::default(),
    );

    let ItemResult::New(statement) = assessment.unwrap().result else {
        panic!("the statement was not accepted");
    };
    let transactions = &statement.contents().transactions;
    let days: Vec<Date> = transactions
        .iter()
        .map(|transaction| transaction.posted)
        .collect();
    assert_eq!(days, [march(1), march(30)]);
}

#[test]
fn a_history_that_cannot_be_read_stops_the_assessment() {
    let store = InMemoryStore {
        history_problem: Some(StoreProblem::Unavailable),
        ..InMemoryStore::default()
    };

    let group = csv_alone(1);
    let decisions = answered_with(&[], &group, &confirmed());

    assert_eq!(
        assess_group(&group, &decisions, &WITHOUT_AI, &store),
        Err(StoreProblem::Unavailable)
    );
}

#[test]
fn confirmed_values_stay_out_of_debug_output() {
    assert_eq!(format!("{:?}", confirmed()), "ConfirmedStatement { .. }");
}
