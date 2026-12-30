use statementproof_application::StatementGap;

use super::wording::amount;

pub(super) fn is_new(gap: &StatementGap<'_>) -> bool {
    [gap.earlier, gap.later]
        .into_iter()
        .any(|statement| !statement.never_exported().is_empty())
}

pub(super) fn describe(gap: &StatementGap<'_>) -> String {
    let (earlier, later) = (&gap.earlier.revision.key, &gap.later.revision.key);
    let conclusion = match gap.missing_days {
        Some(days) => format!(
            "The statement for {} to {} seems to be missing.",
            days.first(),
            days.last()
        ),
        None => "Both balances should be the same. Compare the two statements.".to_owned(),
    };
    format!(
        "Account ending in {}, {}: the statement up to {} closes with {}, and the next one, \
        from {}, opens with {}. {conclusion}",
        earlier.account.last_digits(),
        earlier.currency.code(),
        earlier.period.last(),
        amount(gap.earlier.closing_balance.cents()),
        later.period.first(),
        amount(gap.later.opening_balance.cents()),
    )
}
