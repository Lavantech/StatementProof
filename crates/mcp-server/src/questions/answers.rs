use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;
use statementproof_application::{Confirmation, ConfirmedStatement, OwnerDecision, ReviewItem};
use statementproof_domain::parse_cents;
use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, StatementPeriod};

use super::question_names::{
    ACCOUNT, BALANCE_DATE, CLOSING_BALANCE, CURRENCY, EXPORT_FOLDER, FIRST_DAY, LAST_DAY,
    OPENING_BALANCE, READ_AGAIN, confirmation_question,
};

const ACCOUNT_DIGITS: usize = 4;
const LONGEST_ANSWER: usize = 100;
const YES: &str = "true";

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

    pub(crate) fn export_folder(&self) -> Option<&Path> {
        self.has(EXPORT_FOLDER)
            .then(|| Path::new(self.get(EXPORT_FOLDER)))
    }

    pub(crate) fn limited_to(mut self, asked: &BTreeSet<String>) -> Self {
        self.0.retain(|name, _| asked.contains(name));
        self
    }

    pub(crate) fn without_long_ones(mut self) -> Self {
        self.0.retain(|_, answer| !is_too_long(answer));
        self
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
        if self.0.values().any(|answer| is_too_long(answer)) {
            return Err(Unreadable("An answer is too long."));
        }
        let next = item.next_decision.clone();
        Ok(OwnerDecision {
            statement: self.read_statement_facts(next.statement)?,
            ..next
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
            currency: self.read_currency()?.or(known.currency),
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

    fn read_currency(&self) -> Result<Option<Currency>, Unreadable> {
        self.answer(CURRENCY, "Choose a currency from the list.", |text| {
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

fn is_too_long(answer: &str) -> bool {
    answer.len() > LONGEST_ANSWER
}
