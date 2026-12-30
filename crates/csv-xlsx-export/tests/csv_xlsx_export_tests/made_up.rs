use statementproof_application::{
    ExportedRow, ExportedTransaction, PostedTransaction, StatementContents, StatementKey,
    VerifiedStatement,
};
use statementproof_domain::{AmountOwed, Currency, Date, MaskedAccount, Money, StatementPeriod};

pub(crate) fn march(day: i8) -> Date {
    Date::new(2026, 3, day).unwrap()
}

pub(crate) fn purchase() -> PostedTransaction {
    PostedTransaction {
        posted: march(5),
        transacted: Some(march(4)),
        amount: Money::from_cents(-123_405, Currency::Cad),
        description: "CAFÉ SYNTHÉTIQUE, \"NORTH\"".to_owned(),
        bank_id: Some("0012345678901234567890".to_owned()),
    }
}

pub(crate) fn refund() -> PostedTransaction {
    PostedTransaction {
        posted: march(9),
        transacted: None,
        amount: Money::from_cents(7, Currency::Cad),
        description: "SYNTHETIC REFUND".to_owned(),
        bank_id: None,
    }
}

pub(crate) fn named(description: &str) -> PostedTransaction {
    PostedTransaction {
        description: description.to_owned(),
        ..refund()
    }
}

pub(crate) fn statement(transactions: &[PostedTransaction]) -> VerifiedStatement {
    let change: i64 = transactions
        .iter()
        .map(|transaction| transaction.amount.cents())
        .sum();
    let contents = StatementContents {
        key: StatementKey {
            account: MaskedAccount::from_printed("0234").unwrap(),
            currency: Currency::Cad,
            period: StatementPeriod::new(march(1), march(31)).unwrap(),
        },
        opening_balance: AmountOwed::from_cents(0),
        closing_balance: AmountOwed::from_cents(-change),
        balance_date: march(31),
        transactions: transactions.to_vec(),
    };
    VerifiedStatement::from_record(contents).unwrap()
}

pub(crate) fn rows_of(transactions: &[PostedTransaction]) -> Vec<ExportedRow> {
    let rows = transactions.iter().map(|transaction| ExportedRow {
        account_digits: "0234".to_owned(),
        currency: "CAD".to_owned(),
        transaction: ExportedTransaction {
            posted: transaction.posted,
            transacted: transaction.transacted,
            cents: transaction.amount.cents(),
            description: transaction.description.clone(),
            bank_id: transaction.bank_id.clone(),
        },
    });
    rows.collect()
}
