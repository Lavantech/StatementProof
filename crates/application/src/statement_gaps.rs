use std::collections::BTreeMap;

use statementproof_domain::{Currency, MaskedAccount, StatementPeriod};

use crate::RecordedStatement;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatementGap<'a> {
    pub earlier: &'a RecordedStatement,
    pub later: &'a RecordedStatement,
    pub missing_days: Option<StatementPeriod>,
}

#[must_use]
pub fn find_gaps(recorded: &[RecordedStatement]) -> Vec<StatementGap<'_>> {
    let mut accounts: BTreeMap<(&MaskedAccount, Currency), Vec<&RecordedStatement>> =
        BTreeMap::new();
    for statement in recorded {
        let key = &statement.revision.key;
        let account = (&key.account, key.currency);
        accounts.entry(account).or_default().push(statement);
    }
    accounts.into_values().flat_map(gaps_between).collect()
}

fn gaps_between(mut statements: Vec<&RecordedStatement>) -> Vec<StatementGap<'_>> {
    statements.sort_by_key(|statement| statement.revision.key.period);
    let followers = statements.iter().skip(1);
    statements
        .iter()
        .zip(followers)
        .filter(|(earlier, later)| earlier.closing_balance != later.opening_balance)
        .map(|(earlier, later)| {
            let next_period = later.revision.key.period;
            StatementGap {
                earlier,
                later,
                missing_days: earlier.revision.key.period.days_before(next_period),
            }
        })
        .collect()
}
