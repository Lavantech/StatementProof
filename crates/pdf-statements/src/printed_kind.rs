use std::ops::RangeInclusive;

use statementproof_application::PrintedPage;
use statementproof_domain::TransactionKind;

pub(crate) fn printed_kind(
    page: &PrintedPage,
    lines: &RangeInclusive<usize>,
    read: TransactionKind,
) -> Option<TransactionKind> {
    let mut printed = page
        .columns_on(lines)
        .filter_map(|(_, column)| kind_named(column))
        .filter(|kind| kind.increases_debt() == read.increases_debt());
    let first = printed.next()?;
    printed.all(|other| other == first).then_some(first)
}

fn kind_named(column: &str) -> Option<TransactionKind> {
    let code = column.trim().to_lowercase().replace(' ', "_");
    code.parse().ok()
}
