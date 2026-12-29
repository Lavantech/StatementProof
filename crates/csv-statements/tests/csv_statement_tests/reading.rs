use statementproof_application::{
    ConfirmedFacts, FormatDetector, ParsedRow, ParsedStatement, StatementParser,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::{Date, SourceFormat};

pub(crate) type ExpectedRow = (u64, Option<Date>, Option<Date>, &'static str, i64, i64);

pub(crate) fn date(month: i8, day: i8) -> Option<Date> {
    Some(Date::new(2026, month, day).unwrap())
}

pub(crate) fn parse(document: &str) -> ParsedStatement {
    parse_with(document, ConfirmedFacts::default())
}

pub(crate) fn parse_with(document: &str, confirmed: ConfirmedFacts) -> ParsedStatement {
    assert_eq!(
        CsvStatementReader.detect(document.as_bytes()),
        SourceFormat::Csv
    );
    CsvStatementReader
        .parse(document.as_bytes(), &confirmed)
        .unwrap()
}

pub(crate) fn assert_rows(rows: &[ParsedRow], expected: &[ExpectedRow]) {
    let actual: Vec<_> = rows
        .iter()
        .map(|row| {
            let transaction = row.outcome.as_ref().unwrap();
            (
                row.line,
                transaction.transaction_date(),
                transaction.posting_date(),
                transaction.description(),
                transaction.source_amount().cents(),
                transaction.customer_amount().cents(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
}

pub(crate) fn source_ids(statement: &ParsedStatement) -> Vec<Option<&str>> {
    statement
        .rows
        .iter()
        .map(|row| row.outcome.as_ref().unwrap().source_id())
        .collect()
}
