use std::collections::BTreeSet;

use csv::StringRecord;
use statementproof_application::{
    ConfirmedFacts, FormatDetector, ParsedRow, ParsedStatement, RowProblem, StatementParser,
    StatementProblem,
};
use statementproof_domain::SourceFormat;
use statementproof_statement_text::parse_cents;

use crate::file_facts::establish_facts;
use crate::layout::{Layout, find_layout, is_recognized};
use crate::lines::{DELIMITERS, filled_lines, only_record, read_row};
use crate::rows::parse_row;

const MAX_LINES: usize = 200_000;

pub struct CsvStatementReader;

impl FormatDetector for CsvStatementReader {
    fn detect(&self, document: &[u8]) -> SourceFormat {
        if is_recognized(document) {
            SourceFormat::Csv
        } else {
            SourceFormat::Unknown
        }
    }
}

impl StatementParser for CsvStatementReader {
    fn parse(
        &self,
        document: &[u8],
        confirmed: &ConfirmedFacts,
    ) -> Result<ParsedStatement, StatementProblem> {
        if filled_lines(document).nth(MAX_LINES).is_some() {
            return Err(StatementProblem::TooManyLines);
        }
        let Layout {
            header_line,
            delimiter,
            columns,
            unused_columns,
        } = find_layout(document, confirmed)?;

        let rows: Vec<(u64, Result<StringRecord, RowProblem>)> = filled_lines(document)
            .filter(|(line, _)| header_line.is_none_or(|header| *line > header))
            .map(|(line, text)| (line, read_row(text, delimiter, columns.count)))
            .collect();
        let readable: Vec<&StringRecord> = rows
            .iter()
            .filter_map(|(_, row)| row.as_ref().ok())
            .collect();
        let facts = establish_facts(&columns, &readable, confirmed)?;

        Ok(ParsedStatement {
            header_line,
            rows: rows
                .into_iter()
                .map(|(line, row)| ParsedRow {
                    line,
                    outcome: row.and_then(|row| parse_row(&row, &columns, &facts)),
                })
                .collect(),
            unused_columns,
        })
    }

    fn amounts_in(&self, document: &[u8]) -> BTreeSet<u64> {
        filled_lines(document)
            .take(MAX_LINES)
            .flat_map(|(_, line)| amounts_of(line))
            .collect()
    }
}

fn amounts_of(line: &[u8]) -> impl Iterator<Item = u64> {
    DELIMITERS
        .into_iter()
        .filter_map(|delimiter| only_record(line, delimiter))
        .flat_map(|record| {
            let cents = record.iter().filter_map(|cell| parse_cents(cell.trim()));
            cents.map(i64::unsigned_abs).collect::<Vec<u64>>()
        })
}
