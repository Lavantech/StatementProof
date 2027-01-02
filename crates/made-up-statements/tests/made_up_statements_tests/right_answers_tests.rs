use std::collections::BTreeSet;

use statementproof_application::ReviewCause;
use statementproof_made_up_statements::{
    Line, MadeUpStatement, Score, Verdict, made_up_statements,
};

use crate::stand_in::{measure_with, statement};

const MANY: usize = 500;

fn does_not_add_up() -> MadeUpStatement {
    let mut statement = statement("One printed date");
    for line in &mut statement.pages[0] {
        if let Line::Text(text) = line {
            *text = text.replace("$588.90", "$599.00");
        }
    }
    statement
}

#[test]
fn every_made_up_statement_passes_every_check_when_it_is_read_right() {
    for statement in &made_up_statements(MANY) {
        let lines = statement.pages.concat();
        let entries = lines.iter().filter(|line| matches!(line, Line::Entry(_)));

        let measured = measure_with(statement, |_, _| {});

        assert_eq!(measured.verdict, Verdict::Right, "{}", statement.name);
        let expected = Score {
            found: entries.count(),
            ..Score::default()
        };
        assert_eq!(measured.score, expected, "{}", statement.name);
    }
}

#[test]
fn a_right_reading_of_a_statement_that_does_not_add_up_still_waits() {
    let measured = measure_with(&does_not_add_up(), |_, _| {});

    assert!(measured.score.is_right());
    let causes = [
        ReviewCause::BalanceChangeDiffers,
        ReviewCause::PostingDateMissing,
    ];
    assert_eq!(measured.verdict, Verdict::Waits(BTreeSet::from(causes)));
}

#[test]
fn a_single_date_is_right_under_either_name() {
    let measured = measure_with(&statement("One printed date"), |_, answer| {
        for transaction in answer {
            transaction.posting_date = transaction.transaction_date.take();
        }
    });

    assert_eq!(measured.verdict, Verdict::Right);
}

#[test]
fn a_description_may_hold_more_words_of_its_line() {
    let measured = measure_with(&statement("Two printed dates"), |_, answer| {
        let row = &mut answer[3];
        row.description = format!("{} {}", row.description, row.amount);
    });

    assert_eq!(measured.verdict, Verdict::Right);
}
