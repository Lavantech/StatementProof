use std::thread;
use std::time::Duration;

use statementproof_model_measurement::{Contents, Line, MADE_UP_STATEMENTS, Score, Verdict};

use crate::stand_in::{Answer, measure_with, statement};

#[test]
fn every_made_up_statement_passes_every_check_when_it_is_read_right() {
    for statement in MADE_UP_STATEMENTS {
        let found = match statement.contents {
            Contents::Pdf(pages) => pages
                .concat()
                .iter()
                .filter(|line| matches!(line, Line::Entry(_)))
                .count(),
            Contents::Csv { columns, .. } => {
                columns.iter().filter(|(_, field)| field.is_some()).count()
            }
        };

        let measured = measure_with(statement, |_| {}).unwrap();

        assert_eq!(measured.verdict, Verdict::Right, "{}", statement.name);
        let expected = Score {
            found,
            ..Score::default()
        };
        assert_eq!(measured.score, expected, "{}", statement.name);
    }
}

#[test]
fn a_single_date_is_right_under_either_name() {
    let measured = measure_with(statement("One printed date"), |answer| {
        let Answer::Page(_, transactions) = answer else {
            unreachable!()
        };
        for transaction in transactions {
            transaction.posting_date = transaction.transaction_date.take();
        }
    });

    assert_eq!(measured.unwrap().verdict, Verdict::Right);
}

#[test]
fn a_description_may_hold_more_words_of_its_line() {
    let measured = measure_with(statement("Two printed dates"), |answer| {
        let Answer::Page(_, transactions) = answer else {
            unreachable!()
        };
        let row = &mut transactions[3];
        row.description = format!("{} {}", row.description, row.amount);
    });

    assert_eq!(measured.unwrap().verdict, Verdict::Right);
}

#[test]
fn the_time_of_the_model_is_measured() {
    let pause = Duration::from_millis(20);

    let measured = measure_with(statement("One printed date"), |_| thread::sleep(pause));

    assert!(measured.unwrap().time >= pause);
}
