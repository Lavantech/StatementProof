use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use statementproof_application::{
    Confirmation, ConfirmedColumns, ConfirmedFacts, ConfirmedStatement, DateOrder, MatchedColumn,
    OwnerDecision, ReviewItem, StatementField, UnknownColumns,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, MaskedAccount, SourceSign, StatementPeriod,
};
use statementproof_statement_text::parse_cents;

const ACCOUNT_DIGITS: usize = 4;
pub(crate) const MONTH_FIRST: &str = "month_first";
pub(crate) const DAY_FIRST: &str = "day_first";
pub(crate) const PURCHASES_POSITIVE: &str = "purchases_positive";
pub(crate) const PURCHASES_NEGATIVE: &str = "purchases_negative";
pub(crate) const NOT_USED: &str = "not_used";
const NO_REVISION: u32 = 0;

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub(crate) struct DecisionForm {
    pub(crate) revision: String,
    pub(crate) account: String,
    pub(crate) first_day: String,
    pub(crate) last_day: String,
    pub(crate) opening_balance: String,
    pub(crate) closing_balance: String,
    pub(crate) balance_date: String,
    pub(crate) currency: String,
    pub(crate) columns: String,
    pub(crate) csv_currency: String,
    pub(crate) date_order: String,
    pub(crate) source_sign: String,
    #[serde(flatten)]
    chosen_fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unreadable {
    pub(crate) reason: &'static str,
}

impl DecisionForm {
    pub(crate) fn chosen_for(&self, position: usize) -> Option<&str> {
        self.chosen_fields
            .get(&column_input(position))
            .map(String::as_str)
    }

    pub(crate) fn confirms(&self, confirmation: Confirmation) -> bool {
        self.chosen_fields
            .contains_key(&confirmation_input(confirmation))
    }

    pub(crate) fn read(&self, item: &ReviewItem) -> Result<OwnerDecision, Unreadable> {
        let next = item.next_decision.clone();
        let columns = match item.group.unknown_columns() {
            Some(unknown) => self.read_match(unknown)?,
            None => self.read_names()?,
        };
        Ok(OwnerDecision {
            revision: self.revision.parse().unwrap_or(NO_REVISION),
            csv: self.read_csv_facts(columns, next.csv)?,
            statement: self.read_statement_facts(next.statement)?,
            sources: next.sources,
        })
    }

    fn read_match(&self, unknown: &UnknownColumns) -> Result<Option<ConfirmedColumns>, Unreadable> {
        if self.chosen_for(0).is_none() {
            return Ok(None);
        }
        let columns = unknown
            .columns
            .iter()
            .enumerate()
            .map(|(position, column)| {
                let field = match self.chosen_for(position) {
                    Some(NOT_USED) => None,
                    Some(code) if let Some(field) = StatementField::from_code(code) => Some(field),
                    _ => {
                        return Err(Unreadable {
                            reason: "Choose what each column holds.",
                        });
                    }
                };
                Ok(MatchedColumn {
                    name: column.name.clone(),
                    field,
                })
            });
        let columns: Vec<MatchedColumn> = columns.collect::<Result<_, _>>()?;
        let mut used = BTreeSet::new();
        let is_used_twice =
            |field: StatementField| field != StatementField::Amount && !used.insert(field);
        if columns
            .iter()
            .filter_map(|column| column.field)
            .any(is_used_twice)
        {
            return Err(Unreadable {
                reason: "Two columns cannot hold the same, unless both hold an amount.",
            });
        }
        Ok(Some(ConfirmedColumns::Matched(columns)))
    }

    fn read_names(&self) -> Result<Option<ConfirmedColumns>, Unreadable> {
        answer(&self.columns, "The column names are empty.", |text| {
            let names = text.split(',').map(|name| name.trim().to_owned());
            Some(ConfirmedColumns::Named(names.collect()))
        })
    }

    fn read_csv_facts(
        &self,
        columns: Option<ConfirmedColumns>,
        known: ConfirmedFacts,
    ) -> Result<ConfirmedFacts, Unreadable> {
        let date_order = answer(
            &self.date_order,
            "Choose the order of day and month.",
            |text| match text {
                MONTH_FIRST => Some(DateOrder::MonthFirst),
                DAY_FIRST => Some(DateOrder::DayFirst),
                _ => None,
            },
        )?;
        let source_sign = answer(
            &self.source_sign,
            "Choose how the file writes a purchase.",
            |text| match text {
                PURCHASES_POSITIVE => Some(SourceSign::PurchasesPositive),
                PURCHASES_NEGATIVE => Some(SourceSign::PurchasesNegative),
                _ => None,
            },
        )?;
        Ok(ConfirmedFacts {
            columns: columns.or(known.columns),
            currency: read_currency(&self.csv_currency)?.or(known.currency),
            date_order: date_order.or(known.date_order),
            source_sign: source_sign.or(known.source_sign),
        })
    }

    fn read_statement_facts(
        &self,
        known: ConfirmedStatement,
    ) -> Result<ConfirmedStatement, Unreadable> {
        let account = answer(
            &self.account,
            "Write the last four digits of the account number.",
            |text| {
                let is_four_digits =
                    text.len() == ACCOUNT_DIGITS && text.bytes().all(|byte| byte.is_ascii_digit());
                is_four_digits
                    .then(|| MaskedAccount::from_printed(text))
                    .flatten()
            },
        )?;
        let period = self.read_period()?;
        let last_day = period.map(StatementPeriod::last);
        Ok(ConfirmedStatement {
            account: account.or(known.account),
            period: period.or(known.period),
            opening_balance: read_balance(&self.opening_balance)?.or(known.opening_balance),
            closing_balance: read_balance(&self.closing_balance)?.or(known.closing_balance),
            balance_date: read_date(&self.balance_date)?
                .or(known.balance_date)
                .or(last_day),
            currency: read_currency(&self.currency)?.or(known.currency),
            confirmations: Confirmation::ALL
                .into_iter()
                .filter(|confirmation| self.confirms(*confirmation))
                .chain(known.confirmations)
                .collect(),
        })
    }

    fn read_period(&self) -> Result<Option<StatementPeriod>, Unreadable> {
        match (read_date(&self.first_day)?, read_date(&self.last_day)?) {
            (None, None) => Ok(None),
            (Some(first), Some(last)) => {
                StatementPeriod::new(first, last)
                    .map(Some)
                    .ok_or(Unreadable {
                        reason: "The first day is after the last day.",
                    })
            }
            _ => Err(Unreadable {
                reason: "The statement period needs a first and a last day.",
            }),
        }
    }
}

pub(crate) fn column_input(position: usize) -> String {
    format!("column-{position}")
}

pub(crate) fn confirmation_input(confirmation: Confirmation) -> String {
    format!("confirm-{}", confirmation.code())
}

fn read_balance(text: &str) -> Result<Option<AmountOwed>, Unreadable> {
    answer(text, "Write a balance such as 1,234.56.", |text| {
        parse_cents(text).map(AmountOwed::from_cents)
    })
}

fn read_date(text: &str) -> Result<Option<Date>, Unreadable> {
    answer(text, "Write a date such as 2026-01-31.", |text| {
        text.parse().ok()
    })
}

fn read_currency(text: &str) -> Result<Option<Currency>, Unreadable> {
    answer(text, "Choose a currency from the list.", |text| {
        Currency::from_code(text).ok()
    })
}

fn answer<T>(
    text: &str,
    reason: &'static str,
    read: impl FnOnce(&str) -> Option<T>,
) -> Result<Option<T>, Unreadable> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    read(text).map(Some).ok_or(Unreadable { reason })
}
