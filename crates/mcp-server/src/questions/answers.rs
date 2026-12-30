use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use statementproof_application::{
    Confirmation, ConfirmedColumns, ConfirmedFacts, ConfirmedStatement, DateOrder, MatchedColumn,
    OwnerDecision, ReviewItem, StatementField, UnknownColumns,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, MaskedAccount, SourceSign, StatementPeriod,
};
use statementproof_statement_text::parse_cents;

const ACCOUNT_DIGITS: usize = 4;
const YES: &str = "true";
pub(super) const ACCOUNT: &str = "account";
pub(super) const FIRST_DAY: &str = "first_day";
pub(super) const LAST_DAY: &str = "last_day";
pub(super) const OPENING_BALANCE: &str = "opening_balance";
pub(super) const CLOSING_BALANCE: &str = "closing_balance";
pub(super) const BALANCE_DATE: &str = "balance_date";
pub(super) const CURRENCY: &str = "currency";
pub(super) const COLUMN_NAMES: &str = "column_names";
pub(super) const CSV_CURRENCY: &str = "csv_currency";
pub(super) const DATE_ORDER: &str = "date_order";
pub(super) const SOURCE_SIGN: &str = "purchase_sign";
pub(super) const READ_AGAIN: &str = "read_again";
pub(super) const ANSWER_AGAIN: &str = "answer_again";
pub(super) const MONTH_FIRST: &str = "month_first";
pub(super) const DAY_FIRST: &str = "day_first";
pub(super) const PURCHASES_POSITIVE: &str = "positive";
pub(super) const PURCHASES_NEGATIVE: &str = "negative";
pub(super) const NOT_USED: &str = "not_used";

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct Answers(BTreeMap<String, String>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unreadable(pub(crate) &'static str);

impl From<BTreeMap<String, String>> for Answers {
    fn from(answers: BTreeMap<String, String>) -> Self {
        Self(
            answers
                .into_iter()
                .map(|(name, answer)| (name, answer.trim().to_owned()))
                .collect(),
        )
    }
}

impl From<Value> for Answers {
    fn from(content: Value) -> Self {
        let Value::Object(content) = content else {
            return Self::default();
        };
        let answers = content.into_iter().map(|(name, answer)| {
            let answer = match answer {
                Value::String(text) => text,
                Value::Null => String::new(),
                other => other.to_string(),
            };
            (name, answer)
        });
        answers.collect::<BTreeMap<_, _>>().into()
    }
}

impl Answers {
    pub(crate) fn asks_to_read_again(&self) -> bool {
        self.is_yes(READ_AGAIN)
    }

    pub(crate) fn asks_to_answer_again(&self) -> bool {
        self.is_yes(ANSWER_AGAIN)
    }

    pub(crate) fn without_another_reading(mut self) -> Self {
        self.0.remove(READ_AGAIN);
        self
    }

    pub(super) fn get(&self, name: &str) -> &str {
        self.0.get(name).map_or("", String::as_str)
    }

    pub(super) fn has(&self, name: &str) -> bool {
        !self.get(name).is_empty()
    }

    pub(super) fn is_yes(&self, name: &str) -> bool {
        self.get(name) == YES
    }

    pub(crate) fn read(&self, item: &ReviewItem) -> Result<OwnerDecision, Unreadable> {
        let next = item.next_decision.clone();
        let columns = match item.group.unknown_columns() {
            Some(unknown) => self.read_match(unknown)?,
            None => self.read_names()?,
        };
        Ok(OwnerDecision {
            csv: self.read_csv_facts(columns, next.csv)?,
            statement: self.read_statement_facts(next.statement)?,
            ..next
        })
    }

    fn read_match(&self, unknown: &UnknownColumns) -> Result<Option<ConfirmedColumns>, Unreadable> {
        if !self.has(&column_question(0)) {
            return Ok(None);
        }
        let columns = unknown
            .columns
            .iter()
            .enumerate()
            .map(|(position, column)| {
                let field = match self.get(&column_question(position)) {
                    NOT_USED => None,
                    code => Some(
                        StatementField::from_code(code)
                            .ok_or(Unreadable("Choose what each column holds."))?,
                    ),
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
            return Err(Unreadable(
                "Two columns cannot hold the same, unless both hold an amount.",
            ));
        }
        Ok(Some(ConfirmedColumns::Matched(columns)))
    }

    fn read_names(&self) -> Result<Option<ConfirmedColumns>, Unreadable> {
        self.answer(COLUMN_NAMES, "Write the names of the columns.", |text| {
            let names = text.split(',').map(|name| name.trim().to_owned());
            Some(ConfirmedColumns::Named(names.collect()))
        })
    }

    fn read_csv_facts(
        &self,
        columns: Option<ConfirmedColumns>,
        known: ConfirmedFacts,
    ) -> Result<ConfirmedFacts, Unreadable> {
        let date_order =
            self.answer(
                DATE_ORDER,
                "Choose the order of day and month.",
                |text| match text {
                    MONTH_FIRST => Some(DateOrder::MonthFirst),
                    DAY_FIRST => Some(DateOrder::DayFirst),
                    _ => None,
                },
            )?;
        let source_sign = self.answer(
            SOURCE_SIGN,
            "Choose how the file writes a purchase.",
            |text| match text {
                PURCHASES_POSITIVE => Some(SourceSign::PurchasesPositive),
                PURCHASES_NEGATIVE => Some(SourceSign::PurchasesNegative),
                _ => None,
            },
        )?;
        Ok(ConfirmedFacts {
            columns: columns.or(known.columns),
            currency: self.read_currency(CSV_CURRENCY)?.or(known.currency),
            date_order: date_order.or(known.date_order),
            source_sign: source_sign.or(known.source_sign),
        })
    }

    fn read_statement_facts(
        &self,
        known: ConfirmedStatement,
    ) -> Result<ConfirmedStatement, Unreadable> {
        let account = self.answer(
            ACCOUNT,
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
            opening_balance: self
                .read_balance(OPENING_BALANCE)?
                .or(known.opening_balance),
            closing_balance: self
                .read_balance(CLOSING_BALANCE)?
                .or(known.closing_balance),
            balance_date: self
                .read_date(BALANCE_DATE)?
                .or(known.balance_date)
                .or(last_day),
            currency: self.read_currency(CURRENCY)?.or(known.currency),
            confirmations: Confirmation::ALL
                .into_iter()
                .filter(|confirmation| self.is_yes(&confirmation_question(*confirmation)))
                .chain(known.confirmations)
                .collect(),
        })
    }

    fn read_period(&self) -> Result<Option<StatementPeriod>, Unreadable> {
        match (self.read_date(FIRST_DAY)?, self.read_date(LAST_DAY)?) {
            (None, None) => Ok(None),
            (Some(first), Some(last)) => StatementPeriod::new(first, last)
                .map(Some)
                .ok_or(Unreadable("The first day is after the last day.")),
            _ => Err(Unreadable(
                "The statement period needs a first and a last day.",
            )),
        }
    }

    fn read_balance(&self, name: &str) -> Result<Option<AmountOwed>, Unreadable> {
        self.answer(name, "Write a balance such as 1,234.56.", |text| {
            parse_cents(text).map(AmountOwed::from_cents)
        })
    }

    fn read_date(&self, name: &str) -> Result<Option<Date>, Unreadable> {
        self.answer(name, "Write a date such as 2026-01-31.", |text| {
            text.parse().ok()
        })
    }

    fn read_currency(&self, name: &str) -> Result<Option<Currency>, Unreadable> {
        self.answer(name, "Choose a currency from the list.", |text| {
            Currency::from_code(text).ok()
        })
    }

    fn answer<T>(
        &self,
        name: &str,
        reason: &'static str,
        read: impl FnOnce(&str) -> Option<T>,
    ) -> Result<Option<T>, Unreadable> {
        if !self.has(name) {
            return Ok(None);
        }
        read(self.get(name)).map(Some).ok_or(Unreadable(reason))
    }
}

pub(super) fn column_question(position: usize) -> String {
    format!("column_{}", position.saturating_add(1))
}

pub(super) fn confirmation_question(confirmation: Confirmation) -> String {
    format!("confirm_{}", confirmation.code())
}
