use std::collections::BTreeSet;

use statementproof_application::{
    PostedTransaction, RecordedDetails, RecordedStatement, StatementContents, StatementKey,
    StatementRevision, VerifiedStatement,
};
use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, Money, StatementPeriod};

const OPENING_BALANCE: i64 = 10_000;

pub(crate) fn day(month: i8, day: i8) -> Date {
    Date::new(2026, month, day).unwrap()
}

pub(crate) fn key(first: Date, last: Date) -> StatementKey {
    StatementKey {
        account: MaskedAccount::from_printed("1234").unwrap(),
        currency: Currency::Cad,
        period: StatementPeriod::new(first, last).unwrap(),
    }
}

pub(crate) fn purchase(
    bank_id: Option<&str>,
    posted: Date,
    description: &str,
    cents: i64,
) -> PostedTransaction {
    PostedTransaction {
        posted,
        transacted: None,
        amount: Money::from_cents(-cents, Currency::Cad),
        description: description.to_owned(),
        bank_id: bank_id.map(str::to_owned),
    }
}

pub(crate) fn statement(
    key: StatementKey,
    transactions: Vec<PostedTransaction>,
) -> VerifiedStatement {
    let charged: i64 = transactions
        .iter()
        .map(|transaction| -transaction.amount.cents())
        .sum();
    let contents = StatementContents {
        balance_date: key.period.last(),
        key,
        opening_balance: AmountOwed::from_cents(OPENING_BALANCE),
        closing_balance: AmountOwed::from_cents(OPENING_BALANCE + charged),
        transactions,
    };
    VerifiedStatement::from_record(contents).unwrap()
}

pub(crate) fn recorded(statement: &VerifiedStatement) -> RecordedStatement {
    let contents = statement.contents();
    let not_exported: BTreeSet<usize> = (0..contents.transactions.len()).collect();
    RecordedStatement {
        revision: StatementRevision {
            key: contents.key.clone(),
            revision: 1,
        },
        opening_balance: contents.opening_balance,
        closing_balance: contents.closing_balance,
        details: Some(RecordedDetails {
            statement: statement.clone(),
            not_exported,
        }),
    }
}
