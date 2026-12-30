use csv::StringRecord;
use statementproof_application::RowProblem;
use statementproof_domain::{Currency, SourceSign};
use statementproof_statement_text::parse_cents;

use crate::columns::AmountColumns;
use crate::rows::cell;

pub(crate) struct RowAmount {
    pub(crate) cents: i64,
    pub(crate) currency: Option<Currency>,
    pub(crate) sign: Option<SourceSign>,
}

pub(crate) fn read_amount(
    row: &StringRecord,
    columns: &AmountColumns,
) -> Result<RowAmount, RowProblem> {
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
