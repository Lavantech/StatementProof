use csv::StringRecord;
use syncengine_application::{
    ConfirmedColumns, ConfirmedFacts, DateOrder, MissingFact, NeededColumn, PrintedColumn,
    StatementProblem, UnknownColumns,
};
use syncengine_statement_text::{parse_cents, parse_date};

use crate::column_names::ColumnNames;
use crate::columns::{Columns, known_fields};
use crate::lines::{DELIMITERS, numbered_lines, only_record, read_row};

const LINES_SEARCHED_FOR_A_HEADER: usize = 50;
const FEWEST_COLUMNS: usize = 3;
const LONGEST_COLUMN_NAME: usize = 60;
const MOST_DIGITS_IN_A_COLUMN_NAME: usize = 3;

pub(crate) struct Layout {
    pub(crate) header_line: Option<u64>,
    pub(crate) delimiter: u8,
    pub(crate) columns: Columns,
    pub(crate) unused_columns: Vec<String>,
}

struct UnknownHeader {
    line: u64,
    delimiter: u8,
    names: Vec<String>,
    first_row: StringRecord,
}

pub(crate) fn is_recognized(document: &[u8]) -> bool {
    find_known_header(document).is_some()
        || find_unknown_header(document).is_some()
        || first_line_is_a_row(document)
}

pub(crate) fn find_layout(
    document: &[u8],
    confirmed: &ConfirmedFacts,
) -> Result<Layout, StatementProblem> {
    if let Some(layout) = find_known_header(document) {
        return Ok(layout);
    }
    if let Some(header) = find_unknown_header(document) {
        return header.read(confirmed.columns.as_ref());
    }
    match &confirmed.columns {
        Some(ConfirmedColumns::Named(names)) => {
            named_layout(document, names).ok_or(StatementProblem::UnrecognizedLayout)
        }
        _ if first_line_is_a_row(document) => Err(StatementProblem::NeedsConfirmation(vec![
            MissingFact::Columns,
        ])),
        _ => Err(StatementProblem::UnrecognizedLayout),
    }
}

impl UnknownHeader {
    fn read(self, confirmed: Option<&ConfirmedColumns>) -> Result<Layout, StatementProblem> {
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        let printed = ColumnNames::printed(&names);
        let columns = match confirmed {
            Some(ConfirmedColumns::Matched(matched))
                if matched.iter().map(|column| &column.name).eq(&self.names) =>
            {
                Columns::find(&ColumnNames::matched(matched))
            }
            _ => Columns::find(&printed),
        };
        match columns {
            Ok(columns) => Ok(Layout {
                header_line: Some(self.line),
                delimiter: self.delimiter,
                unused_columns: columns.unused(&names),
                columns,
            }),
            Err(missing) => Err(StatementProblem::UnknownColumns(
                self.describe(&printed, missing),
            )),
        }
    }

    fn describe(&self, printed: &ColumnNames, missing: Vec<NeededColumn>) -> UnknownColumns {
        let columns = self
            .names
            .iter()
            .zip(&self.first_row)
            .zip(known_fields(printed))
            .map(|((name, example), known_as)| PrintedColumn {
                name: name.clone(),
                example: example.trim().to_owned(),
                known_as,
            });
        UnknownColumns {
            columns: columns.collect(),
            missing,
        }
    }
}

fn find_known_header(document: &[u8]) -> Option<Layout> {
    let mut lines = numbered_lines(document).take(LINES_SEARCHED_FOR_A_HEADER);
    lines.find_map(|(line, text)| {
        DELIMITERS.into_iter().find_map(|delimiter| {
            let header = only_record(text, delimiter)?;
            let names: Vec<&str> = header.iter().collect();
            let columns = Columns::find(&ColumnNames::printed(&names)).ok()?;
            Some(Layout {
                header_line: Some(line),
                delimiter,
                unused_columns: columns.unused(&names),
                columns,
            })
        })
    })
}

fn find_unknown_header(document: &[u8]) -> Option<UnknownHeader> {
    let lines = || {
        numbered_lines(document)
            .take(LINES_SEARCHED_FOR_A_HEADER.saturating_add(1))
            .filter(|(_, text)| !text.trim_ascii().is_empty())
    };
    lines()
        .zip(lines().skip(1))
        .find_map(|((line, header), (_, row))| {
            DELIMITERS.into_iter().find_map(|delimiter| {
                let names = only_record(header, delimiter).filter(holds_names)?;
                let first_row = read_row(row, delimiter, names.len())
                    .ok()
                    .filter(is_a_transaction)?;
                Some(UnknownHeader {
                    line,
                    delimiter,
                    names: names.iter().map(|name| name.trim().to_owned()).collect(),
                    first_row,
                })
            })
        })
}

fn named_layout(document: &[u8], names: &[String]) -> Option<Layout> {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (_, first_line) = numbered_lines(document).next()?;
    let delimiter = DELIMITERS.into_iter().find(|delimiter| {
        only_record(first_line, *delimiter).is_some_and(|row| row.len() == names.len())
    })?;
    let columns = Columns::find(&ColumnNames::printed(&names)).ok()?;
    Some(Layout {
        header_line: None,
        delimiter,
        unused_columns: columns.unused(&names),
        columns,
    })
}

fn first_line_is_a_row(document: &[u8]) -> bool {
    numbered_lines(document).next().is_some_and(|(_, text)| {
        DELIMITERS
            .into_iter()
            .any(|delimiter| only_record(text, delimiter).is_some_and(|row| is_a_transaction(&row)))
    })
}

fn is_a_transaction(row: &StringRecord) -> bool {
    row.len() >= FEWEST_COLUMNS
        && row.iter().any(is_date)
        && row
            .iter()
            .any(|cell| !is_date(cell) && parse_cents(cell).is_some())
}

fn is_date(cell: &str) -> bool {
    [DateOrder::MonthFirst, DateOrder::DayFirst]
        .into_iter()
        .any(|order| parse_date(cell.trim(), order).is_some())
}

fn holds_names(header: &StringRecord) -> bool {
    let filled = || header.iter().filter(|name| !name.trim().is_empty());
    filled().count() >= FEWEST_COLUMNS && filled().all(is_a_name)
}

fn is_a_name(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    text.chars().any(char::is_alphabetic)
        && !text.contains(char::is_control)
        && text.chars().count() <= LONGEST_COLUMN_NAME
        && digits <= MOST_DIGITS_IN_A_COLUMN_NAME
}
