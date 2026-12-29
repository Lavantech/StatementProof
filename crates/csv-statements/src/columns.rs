use statementproof_application::{NeededColumn, StatementField};
use statementproof_domain::Currency;
use strum::IntoEnumIterator;

use crate::column_names::ColumnNames;

pub(crate) struct Columns {
    pub(crate) count: usize,
    pub(crate) source_id: Option<usize>,
    pub(crate) dates: DateColumns,
    pub(crate) description: usize,
    pub(crate) source_type: Option<usize>,
    pub(crate) amount: AmountColumns,
    pub(crate) currency: CurrencySource,
}

#[derive(Clone, Copy)]
pub(crate) enum DateColumns {
    Posted(usize),
    Transacted(usize),
    Both { transacted: usize, posted: usize },
}

pub(crate) enum AmountColumns {
    Signed(usize),
    OnePerCurrency(Vec<(usize, Currency)>),
    DebitAndCredit { debit: usize, credit: usize },
}

pub(crate) enum CurrencySource {
    Column {
        column: usize,
        in_header: Option<Currency>,
    },
    Header(Currency),
    AmountColumn,
    NotStated,
}

impl Columns {
    pub(crate) fn find(names: &ColumnNames) -> Result<Self, Vec<NeededColumn>> {
        let dates = date_columns(names);
        let description = names.best(StatementField::Description);
        let amount = amount_columns(names);
        let currency = amount
            .as_ref()
            .and_then(|amount| currency_source(names, amount));
        let missing: Vec<NeededColumn> = [
            dates.is_none().then_some(NeededColumn::Date),
            description.is_none().then_some(NeededColumn::Description),
            amount.is_none().then_some(NeededColumn::Amount),
            (amount.is_some() && currency.is_none()).then_some(NeededColumn::Currency),
        ]
        .into_iter()
        .flatten()
        .collect();
        match (dates, description, amount, currency) {
            (Some(dates), Some(description), Some(amount), Some(currency)) => Ok(Self {
                count: names.count(),
                source_id: names.best(StatementField::TransactionId),
                dates,
                description,
                source_type: names.best(StatementField::Type),
                amount,
                currency,
            }),
            _ => Err(missing),
        }
    }
}

impl Columns {
    pub(crate) fn unused(&self, names: &[&str]) -> Vec<String> {
        let names = names.iter().map(|name| name.trim()).enumerate();
        names
            .filter(|(position, name)| !name.is_empty() && !self.uses(*position))
            .map(|(_, name)| name.to_owned())
            .collect()
    }

    fn uses(&self, position: usize) -> bool {
        let of_the_amount = match &self.amount {
            AmountColumns::Signed(amount) => *amount == position,
            AmountColumns::OnePerCurrency(columns) => {
                columns.iter().any(|(column, _)| *column == position)
            }
            AmountColumns::DebitAndCredit { debit, credit } => {
                [*debit, *credit].contains(&position)
            }
        };
        let of_the_currency = match self.currency {
            CurrencySource::Column { column, .. } => Some(column),
            CurrencySource::Header(_)
            | CurrencySource::AmountColumn
            | CurrencySource::NotStated => None,
        };
        let others = [
            Some(self.description),
            self.source_id,
            self.source_type,
            self.dates.transacted(),
            self.dates.posted(),
            of_the_currency,
        ];
        of_the_amount || others.contains(&Some(position))
    }
}

impl DateColumns {
    pub(crate) fn transacted(self) -> Option<usize> {
        match self {
            Self::Transacted(transacted) | Self::Both { transacted, .. } => Some(transacted),
            Self::Posted(_) => None,
        }
    }

    pub(crate) fn posted(self) -> Option<usize> {
        match self {
            Self::Posted(posted) | Self::Both { posted, .. } => Some(posted),
            Self::Transacted(_) => None,
        }
    }
}

pub(crate) fn known_fields(names: &ColumnNames) -> Vec<Option<StatementField>> {
    let dates = date_columns(names);
    let holds = |field, position| match field {
        StatementField::TransactionId | StatementField::Description | StatementField::Type => {
            names.best(field) == Some(position)
        }
        StatementField::TransactionDate => {
            dates.and_then(DateColumns::transacted) == Some(position)
        }
        StatementField::PostingDate => dates.and_then(DateColumns::posted) == Some(position),
        StatementField::Amount
        | StatementField::Debit
        | StatementField::Credit
        | StatementField::Currency => names.all(field).contains(&position),
    };
    (0..names.count())
        .map(|position| StatementField::iter().find(|field| holds(*field, position)))
        .collect()
}

fn date_columns(names: &ColumnNames) -> Option<DateColumns> {
    let columns = (
        names.only(StatementField::TransactionDate).ok()?,
        names.only(StatementField::PostingDate).ok()?,
        names.only_plain_date().ok()?,
    );
    match columns {
        (Some(transacted), Some(posted), None)
        | (Some(transacted), None, Some(posted))
        | (None, Some(posted), Some(transacted)) => Some(DateColumns::Both { transacted, posted }),
        (Some(transacted), None, None) => Some(DateColumns::Transacted(transacted)),
        (None, Some(posted), None) | (None, None, Some(posted)) => {
            Some(DateColumns::Posted(posted))
        }
        _ => None,
    }
}

fn amount_columns(names: &ColumnNames) -> Option<AmountColumns> {
    let amounts = names.all(StatementField::Amount);
    let debit = names.only(StatementField::Debit).ok()?;
    let credit = names.only(StatementField::Credit).ok()?;
    match (amounts.as_slice(), debit, credit) {
        ([amount], None, None) => Some(AmountColumns::Signed(*amount)),
        ([], Some(debit), Some(credit)) => Some(AmountColumns::DebitAndCredit { debit, credit }),
        ([_, _, ..], None, None) => {
            one_per_currency(names, &amounts).map(AmountColumns::OnePerCurrency)
        }
        _ => None,
    }
}

fn one_per_currency(names: &ColumnNames, columns: &[usize]) -> Option<Vec<(usize, Currency)>> {
    let mut found: Vec<(usize, Currency)> = Vec::new();
    for column in columns {
        let currency = names.currency_of(*column)?;
        if found.iter().any(|(_, earlier)| *earlier == currency) {
            return None;
        }
        found.push((*column, currency));
    }
    Some(found)
}

fn currency_source(names: &ColumnNames, amount: &AmountColumns) -> Option<CurrencySource> {
    let column = names.only(StatementField::Currency).ok()?;
    let amount_columns = match amount {
        AmountColumns::Signed(amount) => vec![*amount],
        AmountColumns::DebitAndCredit { debit, credit } => vec![*debit, *credit],
        AmountColumns::OnePerCurrency(_) => {
            return column.is_none().then_some(CurrencySource::AmountColumn);
        }
    };
    let mut stated = amount_columns
        .iter()
        .filter_map(|column| names.currency_of(*column));
    let in_header = stated.next();
    if stated.any(|currency| Some(currency) != in_header) {
        return None;
    }
    Some(match (column, in_header) {
        (Some(column), in_header) => CurrencySource::Column { column, in_header },
        (None, Some(currency)) => CurrencySource::Header(currency),
        (None, None) => CurrencySource::NotStated,
    })
}
