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
use crate::line_reader::LineReader;
use crate::lines::filled_lines;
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

        let mut reader = LineReader::new(delimiter);
        let rows: Vec<(u64, Result<StringRecord, RowProblem>)> = filled_lines(document)
            .filter(|(line, _)| header_line.is_none_or(|header| *line > header))
            .map(|(line, text)| (line, reader.row(text, columns.count)))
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
        let mut readers = LineReader::for_every_delimiter();
        let mut amounts = BTreeSet::new();
        for (_, line) in filled_lines(document).take(MAX_LINES) {
            for record in readers
                .iter_mut()
                .filter_map(|reader| reader.only_record(line))
            {
                let cents = record.iter().filter_map(|cell| parse_cents(cell.trim()));
                amounts.extend(cents.map(i64::unsigned_abs));
            }
        }
        amounts
    }
}
