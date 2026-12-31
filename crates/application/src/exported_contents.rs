use statementproof_domain::TransactionKind::{self, CashAdvance, Fee, Interest, Payment};
use statementproof_domain::{Date, ForeignDetails, private_debug};

use crate::{PostedTransaction, VerifiedExport};

const NAMED_IN_A_STATEMENT: [TransactionKind; 4] = [CashAdvance, Interest, Fee, Payment];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportedContents {
    Statement(ExportedStatement),
    Rows(Vec<ExportedRow>),
}

#[derive(Clone, PartialEq, Eq)]
pub struct ExportedStatement {
    pub account_digits: String,
    pub currency: String,
    pub first_day: Date,
    pub last_day: Date,
    pub balance_cents: i64,
    pub balance_date: Date,
    pub transactions: Vec<ExportedTransaction>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ExportedRow {
    pub account_digits: String,
    pub currency: String,
    pub transaction: ExportedTransaction,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ExportedTransaction {
    pub posted: Date,
    pub transacted: Option<Date>,
    pub kind: Option<TransactionKind>,
    pub cents: i64,
    pub description: String,
    pub category: Option<String>,
    pub foreign: ForeignDetails,
    pub bank_id: Option<String>,
}

impl ExportedContents {
    pub(crate) fn hold_exactly(&self, export: &VerifiedExport<'_>) -> bool {
        match self {
            Self::Statement(statement) => *statement == ExportedStatement::expected_from(export),
            Self::Rows(rows) => *rows == ExportedRow::all_expected_from(export),
        }
    }
}

impl ExportedRow {
    fn all_expected_from(export: &VerifiedExport<'_>) -> Vec<Self> {
        let key = &export.statement().key;
        let transactions = export.transactions().iter();
        transactions
            .map(|transaction| Self {
                account_digits: key.account.last_digits().to_owned(),
                currency: key.currency.code().to_owned(),
                transaction: ExportedTransaction::expected_from(transaction),
            })
            .collect()
    }
}

impl ExportedStatement {
    fn expected_from(export: &VerifiedExport<'_>) -> Self {
        let statement = export.statement();
        Self {
            account_digits: statement.key.account.last_digits().to_owned(),
            currency: statement.key.currency.code().to_owned(),
            first_day: statement.key.period.first(),
            last_day: statement.key.period.last(),
            balance_cents: statement.closing_balance.cents().saturating_neg(),
            balance_date: statement.balance_date,
            transactions: export
                .transactions()
                .iter()
                .map(|transaction| ExportedTransaction {
                    kind: transaction
                        .kind
                        .filter(|kind| NAMED_IN_A_STATEMENT.contains(kind)),
                    ..ExportedTransaction::expected_from(transaction)
                })
                .collect(),
        }
    }
}

impl ExportedTransaction {
    fn expected_from(transaction: &PostedTransaction) -> Self {
        Self {
            posted: transaction.posted,
            transacted: transaction.transacted,
            kind: transaction.kind,
            cents: transaction.amount.cents(),
            description: transaction.description.clone(),
            category: transaction.category.clone(),
            foreign: transaction.foreign.clone(),
            bank_id: transaction.bank_id.clone(),
        }
    }
}

private_debug!(ExportedStatement {});
private_debug!(ExportedRow {});
private_debug!(ExportedTransaction {});
