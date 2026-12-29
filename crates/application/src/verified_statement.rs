use std::fmt;

use syncengine_domain::{
    AmountOwed, Currency, Date, MaskedAccount, Money, StatementPeriod, Transaction,
};

use crate::entry_matching::{Row, readable_rows};
use crate::{Finding, ParsedStatement, StatementEvidence, reconcile};

const LONGEST_DESCRIPTION: usize = 255;

#[derive(Clone)]
pub struct VerifiedStatement {
    account: MaskedAccount,
    currency: Currency,
    period: StatementPeriod,
    closing_balance: AmountOwed,
    balance_date: Date,
    transactions: Vec<PostedTransaction>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PostedTransaction {
    pub posted: Date,
    pub transacted: Option<Date>,
    pub amount: Money,
    pub description: String,
    pub bank_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissingPostingDates {
    #[default]
    BlockExport,
    UseTransactionDates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportBlocker {
    Disagreement(Finding),
    CurrencyNotStated,
    PostingDateMissing { line: u64 },
}

impl VerifiedStatement {
    pub fn verify(
        statement: &ParsedStatement,
        evidence: &StatementEvidence,
        missing_posting_dates: MissingPostingDates,
    ) -> Result<Self, Vec<ExportBlocker>> {
        let reconciliation = reconcile(statement, evidence);
        let rows: Vec<Row<'_>> = readable_rows(statement)
            .into_iter()
            .filter(|row| {
                reconciliation
                    .rows_not_covered
                    .binary_search(&row.line)
                    .is_err()
            })
            .collect();
        let currency = evidence.currency.found().copied().or_else(|| {
            rows.first()
                .map(|row| row.transaction.customer_amount().currency())
        });
        let mut blockers: Vec<ExportBlocker> = reconciliation
            .findings
            .into_iter()
            .map(ExportBlocker::Disagreement)
            .collect();
        if currency.is_none() {
            blockers.push(ExportBlocker::CurrencyNotStated);
        }
        let mut transactions = Vec::new();
        for row in rows {
            match PostedTransaction::from_row(row.transaction, missing_posting_dates) {
                Some(transaction) => transactions.push(transaction),
                None => blockers.push(ExportBlocker::PostingDateMissing { line: row.line }),
            }
        }

        let facts = (
            evidence.account.found(),
            currency,
            evidence.period.found(),
            evidence.closing_balance.found(),
            evidence.balance_date.found(),
        );
        match facts {
            (
                Some(account),
                Some(currency),
                Some(period),
                Some(closing_balance),
                Some(balance_date),
            ) if blockers.is_empty() => Ok(Self {
                account: account.clone(),
                currency,
                period: *period,
                closing_balance: *closing_balance,
                balance_date: *balance_date,
                transactions,
            }),
            _ => Err(blockers),
        }
    }

    #[must_use]
    pub fn account(&self) -> &MaskedAccount {
        &self.account
    }

    #[must_use]
    pub fn currency(&self) -> Currency {
        self.currency
    }

    #[must_use]
    pub fn period(&self) -> StatementPeriod {
        self.period
    }

    #[must_use]
    pub fn closing_balance(&self) -> AmountOwed {
        self.closing_balance
    }

    #[must_use]
    pub fn balance_date(&self) -> Date {
        self.balance_date
    }

    #[must_use]
    pub fn transactions(&self) -> &[PostedTransaction] {
        &self.transactions
    }
}

impl PostedTransaction {
    fn from_row(transaction: &Transaction, missing: MissingPostingDates) -> Option<Self> {
        let transacted = transaction.transaction_date();
        let posted = transaction.posting_date().or(match missing {
            MissingPostingDates::BlockExport => None,
            MissingPostingDates::UseTransactionDates => transacted,
        })?;
        Some(Self {
            posted,
            transacted,
            amount: transaction.customer_amount(),
            description: printable(transaction.description()),
            bank_id: transaction.source_id().map(str::to_owned),
        })
    }
}

fn printable(description: &str) -> String {
    let spaced: String = description
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .take(LONGEST_DESCRIPTION)
        .collect();
    spaced.trim().to_owned()
}

impl fmt::Debug for VerifiedStatement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedStatement")
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for PostedTransaction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PostedTransaction")
            .finish_non_exhaustive()
    }
}
