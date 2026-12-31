use statementproof_application::{
    ExportFiles, ExportFormat, ExportedRow, ExportedTransaction, PostedTransaction,
    StatementContents, StatementKey, VerifiedStatement,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, ForeignDetails, MaskedAccount, Money, StatementPeriod,
    TransactionKind,
};
use statementproof_export_files::OfxCsvXlsx;

pub(crate) fn march(day: i8) -> Date {
    Date::new(2026, 3, day).unwrap()
}

pub(crate) fn purchase() -> PostedTransaction {
    PostedTransaction {
        kind: Some(TransactionKind::Purchase),
        category: None,
        posted: march(5),
        transacted: Some(march(4)),
        amount: Money::from_cents(-123_405, Currency::Cad),
        description: "CAFÉ SYNTHÉTIQUE, \"NORTH\"".to_owned(),
        bank_id: Some("0012345678901234567890".to_owned()),
        foreign: ForeignDetails::default(),
    }
}

pub(crate) fn purchase_abroad() -> PostedTransaction {
    PostedTransaction {
        foreign: foreign([Some("1,002.80"), Some("EUR"), Some("1.23060")]),
        ..purchase()
    }
}

pub(crate) fn detailed_purchase() -> PostedTransaction {
    PostedTransaction {
        category: Some("TRAVEL, FOOD".to_owned()),
        ..purchase_abroad()
    }
}

pub(crate) fn foreign(details: [Option<&str>; 3]) -> ForeignDetails {
    let [amount, currency, exchange_rate] = details.map(|text| text.map(str::to_owned));
    ForeignDetails {
        amount,
        currency,
        exchange_rate,
    }
}

pub(crate) fn refund() -> PostedTransaction {
    PostedTransaction {
        kind: Some(TransactionKind::Refund),
        category: None,
        posted: march(9),
        transacted: None,
        amount: Money::from_cents(7, Currency::Cad),
        description: "SYNTHETIC REFUND".to_owned(),
        bank_id: None,
        foreign: ForeignDetails::default(),
    }
}

pub(crate) fn named(description: &str) -> PostedTransaction {
    PostedTransaction {
        description: description.to_owned(),
        ..refund()
    }
}

fn statement(transactions: &[PostedTransaction]) -> VerifiedStatement {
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

pub(crate) fn write(format: ExportFormat, transactions: &[PostedTransaction]) -> Option<Vec<u8>> {
    let everything = (0..transactions.len()).collect();
    OfxCsvXlsx.write(format, &statement(transactions).export_only(&everything))
}

pub(crate) fn write_text(format: ExportFormat, transactions: &[PostedTransaction]) -> String {
    String::from_utf8(write(format, transactions).unwrap()).unwrap()
}

pub(crate) fn rows_of(transactions: &[PostedTransaction]) -> Vec<ExportedRow> {
    let rows = transactions.iter().map(|transaction| ExportedRow {
        account_digits: "0234".to_owned(),
        currency: "CAD".to_owned(),
        transaction: ExportedTransaction {
            posted: transaction.posted,
            transacted: transaction.transacted,
            kind: transaction.kind,
            category: transaction.category.clone(),
            cents: transaction.amount.cents(),
            description: transaction.description.clone(),
            bank_id: transaction.bank_id.clone(),
            foreign: transaction.foreign.clone(),
        },
    });
    rows.collect()
}
