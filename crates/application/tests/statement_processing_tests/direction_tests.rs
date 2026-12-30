use std::collections::BTreeSet;

use statementproof_application::{
    Assessment, ConfirmedFacts, ConfirmedStatement, Evidence, ItemResult, OwnerDecision,
    OwnerDecisions, ReviewCause, RowProblem, SourceContent, StatementGroup, assess_group, decide,
    take_back_csv_answers,
};
use statementproof_domain::SourceSign::{self, PurchasesNegative, PurchasesPositive};
use statementproof_domain::{AmountOwed, EntryDates};

use crate::agreeing_pair::{Entry, agreeing_pair, march};
use crate::groups::{CSV_ALONE, OPENING_CENTS, PAIR, answered_with, confirmed, intake, source};
use crate::in_memory_store::InMemoryStore;
use crate::scripted_ai::WITHOUT_AI;

const PURCHASES_AND_PAYMENT: [i64; 3] = [-450, -300, 100];
const THERE_AND_BACK: [i64; 2] = [-450, 450];
const PAYMENTS_AND_PURCHASE: [i64; 3] = [450, 300, -100];

fn entries(cents: &[i64], direction: i64) -> Vec<Entry> {
    let entries = cents.iter().zip(5..).map(|(cents, day)| Entry {
        id: None,
        dates: EntryDates::Posted(march(day)),
        description: "SYNTHETIC SHOP",
        cents: cents * direction,
    });
    entries.collect()
}

fn unclear(cents: &[i64], written: SourceSign) -> SourceContent {
    let (right, _) = agreeing_pair(&entries(cents, 1));
    let (reversed, _) = agreeing_pair(&entries(cents, -1));
    let (purchases_positive, purchases_negative) = match written {
        PurchasesPositive => (right, reversed),
        PurchasesNegative => (reversed, right),
    };
    SourceContent::CsvInEitherDirection {
        purchases_positive,
        purchases_negative,
    }
}

fn alone(cents: &[i64], written: SourceSign) -> StatementGroup {
    StatementGroup {
        plan: CSV_ALONE,
        sources: vec![source(1, unclear(cents, written))],
    }
}

fn with_pdf(cents: &[i64], written: SourceSign) -> StatementGroup {
    let (_, evidence) = agreeing_pair(&entries(cents, 1));
    StatementGroup {
        plan: PAIR,
        sources: vec![
            source(1, unclear(cents, written)),
            source(2, SourceContent::Pdf(Ok(evidence))),
        ],
    }
}

fn owes(opening: i64, closing: i64) -> ConfirmedStatement {
    ConfirmedStatement {
        opening_balance: Some(AmountOwed::from_cents(opening)),
        closing_balance: Some(AmountOwed::from_cents(closing)),
        ..confirmed()
    }
}

fn assess(group: &StatementGroup, decisions: &OwnerDecisions) -> Assessment {
    assess_group(group, decisions, &WITHOUT_AI, &InMemoryStore::default()).unwrap()
}

fn exported_cents(assessment: Assessment) -> Vec<i64> {
    let ItemResult::New(statement) = assessment.result else {
        panic!("the statement was not accepted");
    };
    let transactions = &statement.contents().transactions;
    transactions
        .iter()
        .map(|transaction| transaction.amount.cents())
        .collect()
}

fn asks_for_the_direction(assessment: &Assessment) -> bool {
    assessment.result == ItemResult::NeedsReview(BTreeSet::from([ReviewCause::DirectionUnproven]))
}

fn direction_answer(group: &StatementGroup, sign: SourceSign) -> OwnerDecision {
    OwnerDecision {
        csv: ConfirmedFacts {
            source_sign: Some(sign),
            ..ConfirmedFacts::default()
        },
        ..OwnerDecisions::default().next(&group.source_set())
    }
}

#[test]
fn the_balances_prove_which_way_the_csv_writes_purchases() {
    let nothing = OwnerDecisions::default();
    for written in [PurchasesPositive, PurchasesNegative] {
        let group = alone(&PURCHASES_AND_PAYMENT, written);
        let balances = answered_with(&[], &group, &owes(OPENING_CENTS, OPENING_CENTS + 650));
        assert_eq!(
            exported_cents(assess(&group, &balances)),
            PURCHASES_AND_PAYMENT
        );

        for cents in [PURCHASES_AND_PAYMENT, PAYMENTS_AND_PURCHASE] {
            let group = with_pdf(&cents, written);
            assert_eq!(exported_cents(assess(&group, &nothing)), cents);
        }
    }
}

#[test]
fn equal_balances_leave_the_direction_to_the_owner() {
    let balances = owes(OPENING_CENTS, OPENING_CENTS);
    for written in [PurchasesPositive, PurchasesNegative] {
        for (group, values) in [
            (alone(&THERE_AND_BACK, written), balances.clone()),
            (
                with_pdf(&THERE_AND_BACK, written),
                ConfirmedStatement::default(),
            ),
        ] {
            let decisions = answered_with(&[], &group, &values);
            assert!(asks_for_the_direction(&assess(&group, &decisions)));

            let answer = [direction_answer(&group, written)];
            let decisions = answered_with(&answer, &group, &values);
            assert_eq!(exported_cents(assess(&group, &decisions)), THERE_AND_BACK);
        }
    }
}

#[test]
fn typed_balances_that_turn_most_purchases_into_payments_are_asked_about() {
    let group = alone(&PURCHASES_AND_PAYMENT, PurchasesPositive);
    let right = owes(OPENING_CENTS, OPENING_CENTS + 650);
    let swapped = owes(OPENING_CENTS + 650, OPENING_CENTS);
    let with_a_minus_sign = owes(-OPENING_CENTS, -OPENING_CENTS - 650);

    assert!(!asks_for_the_direction(&assess(
        &group,
        &answered_with(&[], &group, &right)
    )));
    for mistyped in [swapped, with_a_minus_sign] {
        let decisions = answered_with(&[], &group, &mistyped);
        assert!(asks_for_the_direction(&assess(&group, &decisions)));

        let answer = [direction_answer(&group, PurchasesPositive)];
        let decisions = answered_with(&answer, &group, &mistyped);
        assert_eq!(
            assess(&group, &decisions).result,
            ItemResult::NeedsReview(BTreeSet::from([ReviewCause::BalanceChangeDiffers]))
        );
    }
}

#[test]
fn one_typed_balance_that_turns_purchases_into_payments_is_asked_about() {
    let typed = |opening: Option<i64>, closing: Option<i64>| ConfirmedStatement {
        opening_balance: opening.map(AmountOwed::from_cents),
        closing_balance: closing.map(AmountOwed::from_cents),
        ..ConfirmedStatement::default()
    };
    let is_asked = |values: &ConfirmedStatement| {
        let mut group = with_pdf(&PURCHASES_AND_PAYMENT, PurchasesPositive);
        if let SourceContent::Pdf(Ok(evidence)) = &mut group.sources[1].content {
            if values.opening_balance.is_some() {
                evidence.opening_balance = Evidence::NotFound;
            }
            if values.closing_balance.is_some() {
                evidence.closing_balance = Evidence::NotFound;
            }
        }
        let decisions = answered_with(&[], &group, values);
        asks_for_the_direction(&assess(&group, &decisions))
    };

    assert!(!is_asked(&typed(Some(OPENING_CENTS), None)));
    assert!(!is_asked(&typed(None, Some(OPENING_CENTS + 650))));
    assert!(is_asked(&typed(Some(OPENING_CENTS + 1300), None)));
    assert!(is_asked(&typed(None, Some(OPENING_CENTS - 650))));
}

#[test]
fn rows_of_zero_count_neither_as_purchases_nor_as_payments() {
    for (cents, is_asked) in [([-450, 0, 100, 0], true), ([-450, -300, 0, 100], false)] {
        let group = alone(&cents, PurchasesPositive);
        let change = -cents.iter().sum::<i64>();
        let balances = owes(OPENING_CENTS, OPENING_CENTS + change);

        let assessment = assess(&group, &answered_with(&[], &group, &balances));

        assert_eq!(asks_for_the_direction(&assessment), is_asked, "{cents:?}");
    }
}

#[test]
fn the_answer_of_the_owner_wins_over_the_reading_with_fewer_unread_rows() {
    for (answer, written) in [
        (PurchasesPositive, PurchasesNegative),
        (PurchasesNegative, PurchasesPositive),
    ] {
        let mut content = unclear(&PURCHASES_AND_PAYMENT, written);
        if let SourceContent::CsvInEitherDirection {
            purchases_positive,
            purchases_negative,
        } = &mut content
        {
            let answered = match answer {
                PurchasesPositive => purchases_positive,
                PurchasesNegative => purchases_negative,
            };
            answered.rows[0].outcome = Err(RowProblem::SignContradictsType);
        }
        let group = StatementGroup {
            plan: CSV_ALONE,
            sources: vec![source(1, content)],
        };
        let balances = owes(OPENING_CENTS, OPENING_CENTS + 650);
        let decisions = answered_with(&[direction_answer(&group, answer)], &group, &balances);

        let assessment = assess(&group, &decisions);

        assert!(matches!(assessment.result, ItemResult::NeedsReview(_)));
    }
}

#[test]
fn a_month_of_payments_is_exported_once_the_owner_says_so() {
    let group = alone(&PAYMENTS_AND_PURCHASE, PurchasesNegative);
    let balances = owes(OPENING_CENTS, OPENING_CENTS - 650);
    let decisions = answered_with(&[], &group, &balances);
    assert!(asks_for_the_direction(&assess(&group, &decisions)));

    let answer = [direction_answer(&group, PurchasesNegative)];
    let decisions = answered_with(&answer, &group, &balances);
    assert_eq!(
        exported_cents(assess(&group, &decisions)),
        PAYMENTS_AND_PURCHASE
    );
}

#[test]
fn balances_that_fit_neither_direction_are_wrong() {
    let group = alone(&PURCHASES_AND_PAYMENT, PurchasesPositive);
    let decisions = answered_with(&[], &group, &owes(OPENING_CENTS, OPENING_CENTS + 1));

    assert_eq!(
        assess(&group, &decisions).result,
        ItemResult::NeedsReview(BTreeSet::from([ReviewCause::BalanceChangeDiffers]))
    );
}

#[test]
fn a_statement_without_amounts_has_no_direction_to_ask_about() {
    for cents in [&[][..], &[0]] {
        let group = with_pdf(cents, PurchasesPositive);

        let exported = exported_cents(assess(&group, &OwnerDecisions::default()));

        assert_eq!(exported, cents);
    }
}

#[test]
fn the_reading_with_fewer_unread_rows_stands_for_the_file() {
    for written in [PurchasesPositive, PurchasesNegative] {
        let mut content = unclear(&PURCHASES_AND_PAYMENT, written);
        let (right, _) = agreeing_pair(&entries(&PURCHASES_AND_PAYMENT, 1));
        if let SourceContent::CsvInEitherDirection {
            purchases_positive,
            purchases_negative,
        } = &mut content
        {
            let reversed = match written {
                PurchasesPositive => purchases_negative,
                PurchasesNegative => purchases_positive,
            };
            reversed.rows[0].outcome = Err(RowProblem::SignContradictsType);
        }

        assert_eq!(content.statement(), Some(&right));
    }
}

#[test]
fn one_decision_holds_the_direction_and_the_statement() {
    let group = alone(&THERE_AND_BACK, PurchasesNegative);
    let decision = OwnerDecision {
        statement: owes(OPENING_CENTS, OPENING_CENTS),
        ..direction_answer(&group, PurchasesNegative)
    };
    let mut store = InMemoryStore::default();

    let read_again = |_: &_| Ok(intake(vec![group.clone()]));
    decide(&decision, read_again, &WITHOUT_AI, &mut store).unwrap();

    assert_eq!(store.decisions, [decision]);
}

#[test]
fn the_direction_of_a_pair_can_be_taken_back() {
    let mut group = with_pdf(&THERE_AND_BACK, PurchasesPositive);
    if let SourceContent::Pdf(Ok(evidence)) = &mut group.sources[1].content {
        evidence.closing_balance = Evidence::NotFound;
    }
    let sources = group.source_set();
    let mut store = InMemoryStore {
        decisions: vec![direction_answer(&group, PurchasesNegative)],
        ..InMemoryStore::default()
    };

    take_back_csv_answers(&sources, &intake(vec![group]), &WITHOUT_AI, &mut store).unwrap();

    assert_eq!(store.decisions.len(), 2);
    assert_eq!(store.decisions[1].csv, ConfirmedFacts::default());
}
