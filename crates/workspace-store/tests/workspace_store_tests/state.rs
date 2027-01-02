use std::path::PathBuf;

use rusqlite::Connection;
use statementproof_application::{
    ItemResult, PostedTransaction, RecordedStatement, StatementContents, StatementHistory,
    StatementKey, VerifiedStatement,
};
use statementproof_domain::{
    AmountOwed, Currency, Date, Fingerprint, ForeignDetails, MaskedAccount, Money, StatementPeriod,
    TransactionKind,
};
use statementproof_workspace_store::{Retention, WorkspaceStore};
use tempfile::TempDir;

pub(crate) struct State {
    folder: TempDir,
}

impl State {
    pub(crate) fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
        }
    }

    pub(crate) fn open(&self) -> WorkspaceStore {
        self.open_with(Retention::Persistent)
    }

    pub(crate) fn open_with(&self, retention: Retention) -> WorkspaceStore {
        WorkspaceStore::open(self.folder.path(), retention).unwrap()
    }

    pub(crate) fn file(&self) -> PathBuf {
        self.folder.path().join("statementproof.sqlite")
    }

    pub(crate) fn raw(&self) -> Connection {
        Connection::open(self.file()).unwrap()
    }

    pub(crate) fn count(&self, table: &str) -> i64 {
        self.raw()
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    }
}

pub(crate) fn everything_in(
    store: &WorkspaceStore,
) -> Vec<(RecordedStatement, Option<VerifiedStatement>)> {
    let with_details = |statement: RecordedStatement| {
        let details = store.details(&statement.revision).unwrap();
        (statement, details)
    };
    let statements = store.statements().unwrap().into_iter();
    statements.map(with_details).collect()
}

pub(crate) fn has_details(store: &WorkspaceStore) -> bool {
    let [(statement, details)] = everything_in(store).try_into().unwrap();
    assert_eq!(statement.transactions.is_some(), details.is_some());
    details.is_some()
}

pub(crate) fn day(month: i8, day: i8) -> Date {
    Date::new(2026, month, day).unwrap()
}

pub(crate) fn key(digits: &str, month: i8) -> StatementKey {
    StatementKey {
        account: MaskedAccount::from_printed(digits).unwrap(),
        currency: Currency::Cad,
        period: StatementPeriod::new(day(month, 1), day(month, 28)).unwrap(),
    }
}

pub(crate) fn cafe() -> PostedTransaction {
    PostedTransaction {
        kind: Some(TransactionKind::Purchase),
        category: None,
        posted: day(3, 5),
        transacted: Some(day(3, 4)),
        amount: Money::from_cents(-450, Currency::Cad),
        description: "SYNTHETIC CAFÉ 'NORTH'".to_owned(),
        bank_id: Some("bank-1".to_owned()),
        foreign: ForeignDetails::default(),
    }
}

pub(crate) fn abroad() -> ForeignDetails {
    ForeignDetails {
        amount: Some("3.29".to_owned()),
        currency: Some("USD".to_owned()),
        exchange_rate: Some("1.36780".to_owned()),
    }
}

pub(crate) fn detailed_purchase() -> PostedTransaction {
    PostedTransaction {
        kind: Some(TransactionKind::CashAdvance),
        category: Some("TRAVEL 'FAR'".to_owned()),
        foreign: abroad(),
        ..cafe()
    }
}

pub(crate) fn refund() -> PostedTransaction {
    PostedTransaction {
        kind: Some(TransactionKind::Refund),
        category: None,
        posted: day(3, 9),
        transacted: None,
        amount: Money::from_cents(7, Currency::Cad),
        description: "SYNTHETIC REFUND".to_owned(),
        bank_id: None,
        foreign: ForeignDetails::default(),
    }
}

pub(crate) fn statement(
    key: StatementKey,
    transactions: Vec<PostedTransaction>,
) -> VerifiedStatement {
    let change: i64 = transactions
        .iter()
        .map(|transaction| transaction.amount.cents())
        .sum();
    let contents = StatementContents {
        balance_date: key.period.last(),
        key,
        opening_balance: AmountOwed::from_cents(10_000),
        closing_balance: AmountOwed::from_cents(10_000 - change),
        transactions,
    };
    VerifiedStatement::from_record(contents).unwrap()
}

pub(crate) fn pdf(number: u8) -> Fingerprint {
    Fingerprint::from_sha256([number; 32])
}

pub(crate) fn record(store: &mut WorkspaceStore, statement: &VerifiedStatement) {
    let result = ItemResult::New(statement.clone());
    store.record_result(&pdf(1), &result).unwrap();
}
