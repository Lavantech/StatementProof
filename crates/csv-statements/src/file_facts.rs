use csv::StringRecord;
use statementproof_application::{ConfirmedFacts, DateOrder, MissingFact, StatementProblem};
use statementproof_domain::{Currency, SourceSign};
use statementproof_statement_text::establish_date_order;

use crate::columns::{Columns, CurrencySource};
use crate::row_amount::read_amount;
use crate::rows::{cell, optional_cell};
use crate::source_sign::establish_source_sign;

pub(crate) struct Facts {
    pub(crate) currency: Option<Currency>,
    pub(crate) date_order: DateOrder,
    pub(crate) source_sign: SourceSign,
}

pub(crate) fn establish_facts(
    columns: &Columns,
    rows: &[&StringRecord],
    confirmed: &ConfirmedFacts,
) -> Result<Facts, StatementProblem> {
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

    match date_order {
        Some(date_order) if currency_is_known => Ok(Facts {
            currency,
            date_order,
            source_sign: source_sign.ok_or(StatementProblem::DirectionUnknown)?,
        }),
        _ => Err(StatementProblem::NeedsConfirmation(
            [
                (!currency_is_known).then_some(MissingFact::Currency),
                date_order.is_none().then_some(MissingFact::DateOrder),
            ]
            .into_iter()
            .flatten()
            .collect(),
        )),
    }
}
