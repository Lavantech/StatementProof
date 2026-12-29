use statementproof_application::DateOrder::{self, DayFirst, MonthFirst};
use statementproof_application::{
    ConfirmedFacts, MissingFact, ParsedRow, RowProblem, StatementParser, StatementProblem,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::Date;

fn parse(
    dates: &[&str],
    date_order: Option<DateOrder>,
) -> Result<Vec<Result<Date, RowProblem>>, StatementProblem> {
    let rows: String = dates
        .iter()
        .map(|date| format!("{date};SYNTHETIC;1.00;\n"))
        .collect();
    let document = format!("Date;Description;Debit (CAD);Credit (CAD)\n{rows}");
    let confirmed = ConfirmedFacts {
        date_order,
        ..ConfirmedFacts::default()
    };
    let posting_date = |row: ParsedRow| row.outcome.map(|entry| entry.posting_date().unwrap());
    CsvStatementReader
        .parse(document.as_bytes(), &confirmed)
        .map(|statement| statement.rows.into_iter().map(posting_date).collect())
}

fn date(month: i8, day: i8) -> Result<Date, RowProblem> {
    Ok(Date::new(2026, month, day).unwrap())
}

#[test]
fn dates_that_read_the_same_in_every_order_need_no_confirmation() {
    for text in [
        "2026-03-02",
        "2026/03/02",
        "20260302",
        "Mar 2, 2026",
        "March 02, 2026",
        "2 Mar 2026",
        "02-Mar-2026",
        "02 Mar 26",
    ] {
        assert_eq!(parse(&[text], None), Ok(vec![date(3, 2)]), "{text}");
    }
    assert_eq!(parse(&["05/05/2026"], None), Ok(vec![date(5, 5)]));
}

#[test]
fn one_clear_date_settles_the_order_for_the_whole_file() {
    assert_eq!(
        parse(&["03/02/2026", "03/25/2026"], None),
        Ok(vec![date(3, 2), date(3, 25)])
    );
    assert_eq!(
        parse(&["03/02/2026", "25/03/2026"], None),
        Ok(vec![date(2, 3), date(3, 25)])
    );
    assert_eq!(
        parse(&["03.02.2026", "25.03.2026"], None),
        Ok(vec![date(2, 3), date(3, 25)])
    );
}

#[test]
fn an_unclear_or_conflicting_order_needs_confirmation() {
    let unclear = Err(StatementProblem::NeedsConfirmation(vec![
        MissingFact::DateOrder,
    ]));

    assert_eq!(parse(&["03/02/2026", "04/05/2026"], None), unclear);
    assert_eq!(parse(&["03/25/2026", "25/03/2026"], None), unclear);
}

#[test]
fn a_confirmed_order_is_used_and_never_bent_for_a_single_row() {
    let dates = ["03/02/2026", "03/25/2026"];

    assert_eq!(
        parse(&dates, Some(MonthFirst)),
        Ok(vec![date(3, 2), date(3, 25)])
    );
    assert_eq!(
        parse(&dates, Some(DayFirst)),
        Ok(vec![date(2, 3), Err(RowProblem::InvalidPostingDate)])
    );
}

#[test]
fn a_date_that_does_not_exist_or_is_incomplete_is_a_problem() {
    for text in [
        "2026-02-29",
        "03/02/26",
        "2026-03-02T09:00",
        "March 2026",
        "",
    ] {
        assert_eq!(
            parse(&[text], None),
            Ok(vec![Err(RowProblem::InvalidPostingDate)]),
            "{text}"
        );
    }
}
