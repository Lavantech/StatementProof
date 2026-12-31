use std::collections::BTreeSet;

use statementproof_application::ReviewCause;
use statementproof_domain::TransactionKind;
use statementproof_made_up_statements::{
    KnownTransaction, Line, MADE_UP_STATEMENTS, MadeUpStatement, Score, Verdict,
};

use crate::stand_in::{measure_with, statement};

const DOES_NOT_ADD_UP: MadeUpStatement = MadeUpStatement {
    name: "Wrong new balance",
    pages: &[&[
        Line::Text("Statement period: Mar 1, 2026 – Mar 31, 2026"),
        Line::Text("Account number: **** **** **** 4821"),
        Line::Text("Previous balance|New balance|Minimum payment"),
        Line::Text("$10.00|$99.00|$10.00"),
        Line::Text("Date|Description|Amount (CAD)"),
        Line::Entry(KnownTransaction {
            dates: &["Mar 3"],
            description: "CORNER CAFE",
            amount: "$12.40",
            kind: TransactionKind::Purchase,
            foreign: None,
        }),
    ]],
};

#[test]
fn every_made_up_statement_passes_every_check_when_it_is_read_right() {
    for statement in MADE_UP_STATEMENTS {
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
    let measured = measure_with(&DOES_NOT_ADD_UP, |_, _| {});

    assert!(measured.score.is_right());
    let causes = [
        ReviewCause::BalanceChangeDiffers,
        ReviewCause::PostingDateMissing,
    ];
    assert_eq!(measured.verdict, Verdict::Waits(BTreeSet::from(causes)));
}

#[test]
fn a_single_date_is_right_under_either_name() {
    let measured = measure_with(statement("One printed date"), |_, answer| {
        for transaction in answer {
            transaction.posting_date = transaction.transaction_date.take();
        }
    });

    assert_eq!(measured.verdict, Verdict::Right);
}

#[test]
fn a_description_may_hold_more_words_of_its_line() {
    let measured = measure_with(statement("Two printed dates"), |_, answer| {
        let row = &mut answer[3];
        row.description = format!("{} {}", row.description, row.amount);
    });

    assert_eq!(measured.verdict, Verdict::Right);
}
