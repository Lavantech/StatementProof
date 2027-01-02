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
        let replace = evidence.is_scanned;
        let account = self.account_printed_in(evidence);
        Cow::Owned(StatementEvidence {
            account: confirm(&evidence.account, account, replace),
            period: confirm(&evidence.period, self.period.as_ref(), replace),
            opening_balance: confirm(
                &evidence.opening_balance,
                self.opening_balance.as_ref(),
                replace,
            ),
            closing_balance: confirm(
                &evidence.closing_balance,
                self.closing_balance.as_ref(),
                replace,
            ),
            balance_date: confirm(&evidence.balance_date, self.balance_date.as_ref(), replace),
            currency: confirm(&evidence.currency, self.currency.as_ref(), replace),
            is_scanned: evidence.is_scanned,
            entries: evidence.entries.clone(),
            text: evidence.text.clone(),
        })
    }

    fn account_printed_in(&self, evidence: &StatementEvidence) -> Option<&MaskedAccount> {
        self.account.as_ref().filter(|account| {
            let Evidence::Conflicting { candidates } = &evidence.account else {
                return true;
            };
            evidence.is_scanned
                || candidates
                    .iter()
                    .any(|candidate| candidate.value == **account)
        })
    }
}

fn confirm<T: Clone>(
    evidence: &Evidence<T>,
    confirmed: Option<&T>,
    replaces_what_was_found: bool,
) -> Evidence<T> {
    let is_open = evidence.found().is_none() || replaces_what_was_found;
    match confirmed {
        Some(value) if is_open => Evidence::Confirmed {
            value: value.clone(),
        },
        _ => evidence.clone(),
    }
}

private_debug!(ConfirmedStatement {});
