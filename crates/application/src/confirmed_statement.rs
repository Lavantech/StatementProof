use std::collections::BTreeSet;
use std::fmt;

use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, StatementPeriod};

use crate::{Confirmation, Evidence, PrintedText, StatementEvidence};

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
    pub fn fill_gaps(&self, evidence: &StatementEvidence) -> StatementEvidence {
        StatementEvidence {
            account: fill_gap(&evidence.account, self.account_printed_in(evidence)),
            period: fill_gap(&evidence.period, self.period.as_ref()),
            opening_balance: fill_gap(&evidence.opening_balance, self.opening_balance.as_ref()),
            closing_balance: fill_gap(&evidence.closing_balance, self.closing_balance.as_ref()),
            balance_date: fill_gap(&evidence.balance_date, self.balance_date.as_ref()),
            currency: fill_gap(&evidence.currency, self.currency.as_ref()),
            entries: evidence.entries.clone(),
            text: evidence.text.clone(),
        }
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

    #[must_use]
    pub fn as_evidence(&self) -> StatementEvidence {
        self.fill_gaps(&StatementEvidence {
            account: Evidence::NotFound,
            period: Evidence::NotFound,
            opening_balance: Evidence::NotFound,
            closing_balance: Evidence::NotFound,
            balance_date: Evidence::NotFound,
            currency: Evidence::NotFound,
            entries: Vec::new(),
            text: PrintedText::default(),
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

impl fmt::Debug for ConfirmedStatement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConfirmedStatement")
            .finish_non_exhaustive()
    }
}
