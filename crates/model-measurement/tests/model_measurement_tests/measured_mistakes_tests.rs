use std::collections::BTreeSet;

use statementproof_application::ReviewCause::{
    AiAnswerUnusable, AiRowUnread, BalanceChangeDiffers, ColumnsUnknown, PdfEntryNotReadByAi,
};
use statementproof_application::{
    AiProblem, Direction, ProposedTransaction, ReviewCause, StatementField,
};
use statementproof_model_measurement::{MeasuringProblem, Score, Verdict};

use crate::stand_in::{Answer, measure_with, statement};

fn waits<const N: usize>(causes: [ReviewCause; N]) -> Verdict {
    Verdict::Waits(BTreeSet::from(causes))
}

fn read_with(
    name: &str,
    mistake: impl Fn(usize, &mut Vec<ProposedTransaction>),
) -> (Score, Verdict) {
    let measured = measure_with(statement(name), |answer| {
        if let Answer::Page(page, transactions) = answer {
            mistake(*page, transactions);
        }
    });
    let measured = measured.unwrap();
    (measured.score, measured.verdict)
}

fn match_with(mistake: impl Fn(&mut Vec<Option<StatementField>>)) -> (Score, Verdict) {
    let measured = measure_with(statement("Dutch column names"), |answer| {
        if let Answer::Columns(columns) = answer {
            mistake(columns);
        }
    });
    let measured = measured.unwrap();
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
                first_line: 4,
                last_line: 4,
                transaction_date: Some("Sep 1".to_owned()),
                posting_date: None,
                description: "a purchase of".to_owned(),
                amount: "$100.00".to_owned(),
                direction: Direction::IncreasesDebt,
            });
        }
    });

    let expected = Score {
        found: 2,
        added: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert_eq!(verdict, waits([BalanceChangeDiffers]));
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
        transactions[1].last_line += 1;
        transactions[1].amount = "3.00".to_owned();
    });

    let expected = Score {
        found: 4,
        wrong_amounts: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert!(matches!(verdict, Verdict::Waits(causes) if causes.contains(&PdfEntryNotReadByAi)));
}

#[test]
fn directions_that_cancel_out_pass_every_check_and_are_reported_as_wrong() {
    let (score, verdict) = read_with("Payments without a sign", |_, transactions| {
        transactions[1].direction = Direction::IncreasesDebt;
        transactions[2].direction = Direction::ReducesDebt;
    });

    let expected = Score {
        found: 5,
        wrong_directions: 2,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert_eq!(verdict, Verdict::WrongButPasses);
}

#[test]
fn text_of_another_line_passes_every_check_and_is_reported_as_wrong() {
    let (score, verdict) = read_with("Foreign amounts", |_, transactions| {
        transactions[0].last_line += 1;
        transactions[0].description = "EUR 120.00".to_owned();
    });

    let expected = Score {
        found: 4,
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
    assert_eq!(verdict, waits([AiAnswerUnusable]));
}

#[test]
fn a_column_without_its_field_is_missed_and_a_needless_one_is_added() {
    let (score, verdict) = match_with(|columns| {
        columns[1] = None;
        columns[5] = Some(StatementField::Amount);
    });

    let expected = Score {
        found: 4,
        missed: 1,
        added: 1,
        ..Score::default()
    };
    assert_eq!(score, expected);
    assert_eq!(verdict, waits([ColumnsUnknown]));
}

#[test]
fn a_column_with_the_wrong_field_is_missed_and_added() {
    let (score, _) = match_with(|columns| columns.swap(0, 1));

    let expected = Score {
        found: 3,
        missed: 2,
        added: 2,
        ..Score::default()
    };
    assert_eq!(score, expected);
}

#[test]
fn columns_without_a_usable_answer_are_missed() {
    let measured = measure_with(statement("German column names"), |answer| {
        *answer = Answer::Nothing(AiProblem::AnswerUnusable);
    });

    let measured = measured.unwrap();
    assert_eq!((measured.score.found, measured.score.missed), (0, 5));
    assert_eq!(measured.verdict, waits([ColumnsUnknown, AiAnswerUnusable]));
}

#[test]
fn a_model_that_cannot_answer_stops_the_measurement() {
    for (problem, stopped_by) in [
        (AiProblem::Unavailable, MeasuringProblem::ModelUnavailable),
        (AiProblem::Refused, MeasuringProblem::ModelRefused),
    ] {
        for name in ["One printed date", "Dutch column names"] {
            let measured = measure_with(statement(name), |answer| {
                *answer = Answer::Nothing(problem);
            });

            assert_eq!(measured, Err(stopped_by));
        }
    }
}
