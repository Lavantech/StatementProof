use statementproof_domain::{
    AmountOwed, Currency, Date, MaskedAccount, StatementPeriod, private_debug,
};
use std::borrow::Cow;
use std::collections::BTreeSet;

use crate::{Confirmation, Evidence, StatementEvidence};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct ConfirmedStatement {
    pub account: Option<MaskedAccount>,
    pub period: Option<StatementPeriod>,
    pub opening_balance: Option<AmountOwed>,
    pub closing_balance: Option<AmountOwed>,
    pub balance_date: Option<Date>,
    pub currency: Option<Currency>,
    pub confirmations: BTreeSet<Confirmation>,
}

impl ConfirmedStatement {
    #[must_use]
    pub fn fill_gaps<'a>(&self, evidence: &'a StatementEvidence) -> Cow<'a, StatementEvidence> {
        if *self == Self::default() {
            return Cow::Borrowed(evidence);
        }
        Cow::Owned(StatementEvidence {
            account: fill_gap(&evidence.account, self.account_printed_in(evidence)),
            period: fill_gap(&evidence.period, self.period.as_ref()),
            opening_balance: fill_gap(&evidence.opening_balance, self.opening_balance.as_ref()),
            closing_balance: fill_gap(&evidence.closing_balance, self.closing_balance.as_ref()),
            balance_date: fill_gap(&evidence.balance_date, self.balance_date.as_ref()),
            currency: fill_gap(&evidence.currency, self.currency.as_ref()),
            entries: evidence.entries.clone(),
            text: evidence.text.clone(),
        })
    }

    fn account_printed_in(&self, evidence: &StatementEvidence) -> Option<&MaskedAccount> {
        self.account.as_ref().filter(|account| {
            let Evidence::Conflicting { candidates } = &evidence.account else {
                return true;
            };
            candidates
                .iter()
                .any(|candidate| candidate.value == **account)
        })
    }
}

fn fill_gap<T: Clone>(evidence: &Evidence<T>, confirmed: Option<&T>) -> Evidence<T> {
    match (evidence, confirmed) {
        (Evidence::NotFound | Evidence::Conflicting { .. }, Some(value)) => Evidence::Confirmed {
            value: value.clone(),
        },
        _ => evidence.clone(),
    }
}

private_debug!(ConfirmedStatement {});
