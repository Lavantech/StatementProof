use std::fmt;

use statementproof_domain::Date;

use crate::{PostedTransaction, VerifiedExport};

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
pub struct ExportedTransaction {
    pub posted: Date,
    pub transacted: Option<Date>,
    pub cents: i64,
    pub description: String,
    pub bank_id: Option<String>,
}

impl ExportedStatement {
    pub(crate) fn expected_from(export: &VerifiedExport<'_>) -> Self {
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
                .map(|transaction| ExportedTransaction::expected_from(transaction))
                .collect(),
        }
    }
}

impl ExportedTransaction {
    fn expected_from(transaction: &PostedTransaction) -> Self {
        Self {
            posted: transaction.posted,
            transacted: transaction.transacted,
            cents: transaction.amount.cents(),
            description: transaction.description.clone(),
            bank_id: transaction.bank_id.clone(),
        }
    }
}

impl fmt::Debug for ExportedStatement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ExportedStatement")
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for ExportedTransaction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ExportedTransaction")
            .finish_non_exhaustive()
    }
}
