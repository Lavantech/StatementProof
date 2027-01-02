use std::collections::BTreeSet;

use statementproof_application::ReviewCause::{
    AiRowUnread, BalanceChangeDiffers, DirectionUnproven, PagesNotRead, PdfEntryNotReadByAi,
    PostingDateMissing,
};
use statementproof_application::{ProposedTransaction, ReviewCause};
use statementproof_domain::{ForeignDetails, TransactionKind};
use statementproof_made_up_statements::{Score, Verdict};

use crate::stand_in::{measure_with, statement};

fn waits<const N: usize>(causes: [ReviewCause; N]) -> Verdict {
    Verdict::Waits(BTreeSet::from(causes))
}

fn read_with(
    name: &str,
    mistake: impl Fn(usize, &mut Vec<ProposedTransaction>),
) -> (Score, Verdict) {
    let measured = measure_with(&statement(name), mistake);
    (measured.score, measured.verdict)
}

#[test]
fn a_transaction_left_out_is_missed() {
    let (score, verdict) = read_with("Two printed dates", |_, transactions| {
        transactions.remove(2);
    });

    let expected = Score {
        found: 5,
        missed: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert_eq!(verdict, waits([BalanceChangeDiffers, PdfEntryNotReadByAi]));
}

#[test]
fn an_example_read_as_a_purchase_is_added() {
    let (score, verdict) = read_with("Page without transactions", |page, transactions| {
        if page == 2 {
            transactions.push(ProposedTransaction {
                category: None,
                first_line: 4,
                last_line: 4,
                transaction_date: Some("Sep 1".to_owned()),
                posting_date: None,
                description: "a purchase of".to_owned(),
                amount: "$100.00".to_owned(),
                kind: TransactionKind::Purchase,
                foreign: ForeignDetails::default(),
            });
        }
    });

    let expected = Score {
        found: 2,
        added: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert_eq!(verdict, waits([BalanceChangeDiffers, PostingDateMissing]));
}

#[test]
fn swapped_dates_are_wrong() {
    let (score, verdict) = read_with("Two printed dates", |_, transactions| {
        let first = &mut transactions[0];
        std::mem::swap(&mut first.transaction_date, &mut first.posting_date);
    });

    let expected = Score {
        found: 6,
        wrong_dates: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert!(matches!(verdict, Verdict::Waits(causes) if causes.contains(&AiRowUnread)));
}

#[test]
fn a_foreign_amount_is_wrong() {
    let (score, verdict) = read_with("Foreign amounts", |_, transactions| {
        transactions[1].amount = "3.00".to_owned();
        transactions[1].foreign = ForeignDetails::default();
    });

    let expected = Score {
        found: 5,
        wrong_amounts: 1,
        wrong_foreign_details: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert!(matches!(verdict, Verdict::Waits(causes) if causes.contains(&PdfEntryNotReadByAi)));
}

#[test]
fn foreign_details_left_out_pass_every_check_and_are_reported_as_wrong() {
    let (score, verdict) = read_with("Foreign amounts", |_, transactions| {
        transactions[2].foreign = ForeignDetails::default();
    });

    let expected = Score {
        found: 5,
        wrong_foreign_details: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert_eq!(verdict, Verdict::WrongButPasses);
}

#[test]
fn directions_that_cancel_out_are_wrong_and_asked_about() {
    let (score, verdict) = read_with("Payments without a sign", |_, transactions| {
        transactions[1].kind = TransactionKind::Purchase;
        transactions[2].kind = TransactionKind::Payment;
    });

    let expected = Score {
        found: 5,
        wrong_types: 2,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert_eq!(verdict, waits([DirectionUnproven]));
}

#[test]
fn text_of_another_line_passes_every_check_and_is_reported_as_wrong() {
    let (score, verdict) = read_with("Foreign amounts", |_, transactions| {
        transactions[0].description = "EUR 111.26".to_owned();
    });

    let expected = Score {
        found: 5,
        wrong_descriptions: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert_eq!(verdict, Verdict::WrongButPasses);
}

#[test]
fn a_transaction_is_compared_with_the_one_it_resembles_most() {
    let (score, _) = read_with("Payments without a sign", |_, transactions| {
        transactions.remove(1);
    });

    let expected = Score {
        found: 4,
        missed: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
}

#[test]
fn a_page_without_a_usable_answer_is_missed_with_every_later_page() {
    let (score, verdict) = read_with("Several pages", |page, transactions| {
        if page == 2 {
            transactions[0].amount = "$9,999.99".to_owned();
        }
    });

    let expected = Score {
        found: 4,
        missed: 5,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert_eq!(verdict, waits([PagesNotRead]));
}

#[test]
fn the_scores_of_many_statements_are_added_up() {
    let one = Score {
        found: 1,
        missed: 2,
        added: 3,
        wrong_dates: 4,
        wrong_amounts: 5,
        wrong_types: 6,
        wrong_descriptions: 7,
        wrong_foreign_details: 8,
    };
    let mut sum = one;

    sum.add(&one);

    let twice = Score {
        found: 2,
        missed: 4,
        added: 6,
        wrong_dates: 8,
        wrong_amounts: 10,
        wrong_types: 12,
        wrong_descriptions: 14,
        wrong_foreign_details: 16,
    };
    assert_eq!(sum, twice);
}
