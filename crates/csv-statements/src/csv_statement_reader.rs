use std::collections::BTreeSet;

use csv::StringRecord;
use statementproof_application::{
    ConfirmedFacts, DateOrder, FormatDetector, MissingFact, ParsedRow, ParsedStatement, RowProblem,
    StatementParser, StatementProblem,
};
use statementproof_domain::{Currency, EntryDates, Money, SourceFormat, SourceSign, Transaction};
use statementproof_statement_text::{establish_date_order, parse_cents, parse_date};

use crate::columns::{AmountColumns, Columns, CurrencySource, DateColumns};
use crate::layout::{Layout, find_layout, is_recognized};
use crate::lines::{DELIMITERS, filled_lines, only_record, read_row};
use crate::source_sign::{establish_source_sign, sign_contradicts_type};

const MAX_LINES: usize = 200_000;

pub struct CsvStatementReader;

struct Facts {
    currency: Option<Currency>,
    date_order: DateOrder,
    source_sign: SourceSign,
}

struct RowAmount {
    cents: i64,
    currency: Option<Currency>,
    sign: Option<SourceSign>,
}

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
        let facts = establish_facts(&columns, &readable, confirmed)
            .map_err(StatementProblem::NeedsConfirmation)?;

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

fn cell(row: &StringRecord, column: usize) -> &str {
    row.get(column).unwrap_or_default().trim()
}

fn establish_facts(
    columns: &Columns,
    rows: &[&StringRecord],
    confirmed: &ConfirmedFacts,
) -> Result<Facts, Vec<MissingFact>> {
    let date_columns = [columns.dates.transacted(), columns.dates.posted()];
    let dates = rows.iter().flat_map(|row| {
        date_columns
            .into_iter()
            .flatten()
            .map(|column| cell(row, column))
    });
    let date_order = confirmed.date_order.or_else(|| establish_date_order(dates));

    let source_sign = confirmed.source_sign.or_else(|| {
        let undirected: Vec<(Option<&str>, i64)> = rows
            .iter()
            .filter_map(|row| Some((row, read_amount(row, &columns.amount).ok()?)))
            .filter(|(_, amount)| amount.sign.is_none())
            .map(|(row, amount)| (optional_cell(row, columns.source_type), amount.cents))
            .collect();
        establish_source_sign(&undirected)
    });

    let currency = match columns.currency {
        CurrencySource::Header(currency) => Some(currency),
        CurrencySource::NotStated => confirmed.currency,
        CurrencySource::Column { .. } | CurrencySource::AmountColumn => None,
    };
    let currency_is_known = currency.is_some()
        || rows.is_empty()
        || !matches!(columns.currency, CurrencySource::NotStated);

    match (date_order, source_sign, currency_is_known) {
        (Some(date_order), Some(source_sign), true) => Ok(Facts {
            currency,
            date_order,
            source_sign,
        }),
        _ => Err([
            (!currency_is_known).then_some(MissingFact::Currency),
            date_order.is_none().then_some(MissingFact::DateOrder),
            source_sign.is_none().then_some(MissingFact::SourceSign),
        ]
        .into_iter()
        .flatten()
        .collect()),
    }
}

fn optional_cell(row: &StringRecord, column: Option<usize>) -> Option<&str> {
    column
        .map(|column| cell(row, column))
        .filter(|text| !text.is_empty())
}

fn parse_row(
    row: &StringRecord,
    columns: &Columns,
    facts: &Facts,
) -> Result<Transaction, RowProblem> {
    let dates = parse_dates(row, &columns.dates, facts.date_order)?;
    let description = row.get(columns.description).unwrap_or_default();
    if description.trim().is_empty() {
        return Err(RowProblem::MissingDescription);
    }
    let source_type = optional_cell(row, columns.source_type);
    let amount = read_amount(row, &columns.amount)?;
    let source_sign = amount.sign.unwrap_or(facts.source_sign);
    if source_type.is_some_and(|text| sign_contradicts_type(text, amount.cents, source_sign)) {
        return Err(RowProblem::SignContradictsType);
    }
    let currency = match columns.currency {
        CurrencySource::Column { column, in_header } => Currency::from_code(cell(row, column))
            .ok()
            .filter(|currency| in_header.is_none_or(|stated| stated == *currency)),
        CurrencySource::AmountColumn => amount.currency,
        CurrencySource::Header(_) | CurrencySource::NotStated => facts.currency,
    }
    .ok_or(RowProblem::UnsupportedCurrency)?;

    Transaction::new(
        optional_cell(row, columns.source_id).map(str::to_owned),
        dates,
        description.to_owned(),
        source_type.map(str::to_owned),
        Money::from_cents(amount.cents, currency),
        source_sign,
    )
    .map_err(|_| RowProblem::InvalidAmount)
}

fn parse_dates(
    row: &StringRecord,
    columns: &DateColumns,
    order: DateOrder,
) -> Result<EntryDates, RowProblem> {
    let transacted =
        |column| parse_date(cell(row, column), order).ok_or(RowProblem::InvalidTransactionDate);
    let posted =
        |column| parse_date(cell(row, column), order).ok_or(RowProblem::InvalidPostingDate);
    match *columns {
        DateColumns::Posted(column) => posted(column).map(EntryDates::Posted),
        DateColumns::Transacted(column) => transacted(column).map(EntryDates::Transacted),
        DateColumns::Both {
            transacted: transaction_column,
            posted: posting_column,
        } => {
            let posted = posted(posting_column)?;
            if cell(row, transaction_column).is_empty() {
                return Ok(EntryDates::Posted(posted));
            }
            let transacted = transacted(transaction_column)?;
            if posted < transacted {
                return Err(RowProblem::PostedBeforeTransacted);
            }
            Ok(EntryDates::Both { transacted, posted })
        }
    }
}

fn read_amount(row: &StringRecord, columns: &AmountColumns) -> Result<RowAmount, RowProblem> {
    match columns {
        AmountColumns::Signed(column) => Ok(RowAmount {
            cents: parse_cents(cell(row, *column)).ok_or(RowProblem::InvalidAmount)?,
            currency: None,
            sign: None,
        }),
        AmountColumns::OnePerCurrency(columns) => {
            let mut filled = columns
                .iter()
                .filter(|(column, _)| !cell(row, *column).is_empty());
            let (Some((column, currency)), None) = (filled.next(), filled.next()) else {
                return Err(RowProblem::InvalidAmount);
            };
            Ok(RowAmount {
                cents: parse_cents(cell(row, *column)).ok_or(RowProblem::InvalidAmount)?,
                currency: Some(*currency),
                sign: None,
            })
        }
        AmountColumns::DebitAndCredit { debit, credit } => {
            read_debit_or_credit(cell(row, *debit), cell(row, *credit))
        }
    }
}

fn read_debit_or_credit(debit: &str, credit: &str) -> Result<RowAmount, RowProblem> {
    let cents_or_zero = |text: &str| match text {
        "" => Ok(0),
        _ => parse_cents(text).ok_or(RowProblem::InvalidAmount),
    };
    let (cents, sign) = match (cents_or_zero(debit)?, cents_or_zero(credit)?) {
        (cents, 0) if cents > 0 => (cents, SourceSign::PurchasesPositive),
        (0, cents) if cents > 0 => (cents, SourceSign::PurchasesNegative),
        _ => return Err(RowProblem::UnclearDebitOrCredit),
    };
    Ok(RowAmount {
        cents,
        currency: None,
        sign: Some(sign),
    })
}
