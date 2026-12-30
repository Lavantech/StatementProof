use csv::StringRecord;
use statementproof_application::{DateOrder, RowProblem};
use statementproof_domain::{Currency, EntryDates, Money, Transaction};
use statementproof_statement_text::parse_date;

use crate::columns::{Columns, CurrencySource, DateColumns};
use crate::file_facts::Facts;
use crate::row_amount::read_amount;
use crate::source_sign::sign_contradicts_type;

pub(crate) fn cell(row: &StringRecord, column: usize) -> &str {
    row.get(column).unwrap_or_default().trim()
}

pub(crate) fn optional_cell(row: &StringRecord, column: Option<usize>) -> Option<&str> {
    column
        .map(|column| cell(row, column))
        .filter(|text| !text.is_empty())
}

pub(crate) fn parse_row(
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
