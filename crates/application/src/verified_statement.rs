use std::fmt;

use statementproof_domain::{
    AmountOwed, Currency, Date, MaskedAccount, Money, StatementPeriod, Transaction,
};

use crate::entry_matching::{Row, readable_rows};
use crate::{
    ConfirmedStatement, Finding, ParsedStatement, Reconciliation, StatementEvidence, reconcile,
    reconcile_proposals, reconcile_without_pdf,
};

const LONGEST_DESCRIPTION: usize = 255;

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedStatement {
    contents: StatementContents,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StatementContents {
    pub key: StatementKey,
    pub opening_balance: AmountOwed,
    pub closing_balance: AmountOwed,
    pub balance_date: Date,
    pub transactions: Vec<PostedTransaction>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StatementKey {
    pub account: MaskedAccount,
    pub currency: Currency,
    pub period: StatementPeriod,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoesNotAddUp;

impl VerifiedStatement {
    pub fn verify(
        statement: &ParsedStatement,
        evidence: &StatementEvidence,
        missing_posting_dates: MissingPostingDates,
    ) -> Result<Self, Vec<ExportBlocker>> {
        let reconciliation = reconcile(statement, evidence);
        Self::conclude(statement, evidence, missing_posting_dates, reconciliation)
    }

    pub fn verify_without_pdf(
        statement: &ParsedStatement,
        confirmed: &ConfirmedStatement,
        missing_posting_dates: MissingPostingDates,
    ) -> Result<Self, Vec<ExportBlocker>> {
        let confirmed = confirmed.as_evidence();
        let reconciliation = reconcile_without_pdf(statement, &confirmed);
        Self::conclude(statement, &confirmed, missing_posting_dates, reconciliation)
    }

    pub fn verify_proposals(
        proposed: &ParsedStatement,
        evidence: &StatementEvidence,
        missing_posting_dates: MissingPostingDates,
    ) -> Result<Self, Vec<ExportBlocker>> {
        let reconciliation = reconcile_proposals(proposed, evidence);
        Self::conclude(proposed, evidence, missing_posting_dates, reconciliation)
    }

    fn conclude(
        statement: &ParsedStatement,
        evidence: &StatementEvidence,
        missing_posting_dates: MissingPostingDates,
        reconciliation: Reconciliation,
    ) -> Result<Self, Vec<ExportBlocker>> {
        let every_row = readable_rows(statement);
        let currency = evidence.currency.found().copied().or_else(|| {
            every_row
                .first()
                .map(|row| row.transaction.customer_amount().currency())
        });
        let rows: Vec<Row<'_>> = every_row
            .into_iter()
            .filter(|row| {
                reconciliation
                    .rows_not_covered
                    .binary_search(&row.line)
                    .is_err()
            })
            .collect();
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
            let is_proven = !reconciliation.unproven_posting_dates.contains(&row.line);
            match PostedTransaction::from_row(row.transaction, is_proven, missing_posting_dates) {
                Some(transaction) => transactions.push(transaction),
                None => blockers.push(ExportBlocker::PostingDateMissing { line: row.line }),
            }
        }
        currency
            .and_then(|currency| contents(evidence, currency, transactions))
            .filter(|_| blockers.is_empty())
            .map(|contents| Self { contents })
            .ok_or(blockers)
    }

    pub fn from_record(contents: StatementContents) -> Result<Self, DoesNotAddUp> {
        let is_one_currency = contents
            .transactions
            .iter()
            .all(|transaction| transaction.amount.currency() == contents.key.currency);
        let closing_balance = contents
            .transactions
            .iter()
            .try_fold(contents.opening_balance, |owed, transaction| {
                owed.after(transaction.amount)
            });
        let adds_up = is_one_currency && closing_balance == Some(contents.closing_balance);
        adds_up.then_some(Self { contents }).ok_or(DoesNotAddUp)
    }

    #[must_use]
    pub fn contents(&self) -> &StatementContents {
        &self.contents
    }

    pub(crate) fn without_bank_ids(mut self) -> Self {
        for transaction in &mut self.contents.transactions {
            transaction.bank_id = None;
        }
        self
    }
}

fn contents(
    evidence: &StatementEvidence,
    currency: Currency,
    transactions: Vec<PostedTransaction>,
) -> Option<StatementContents> {
    Some(StatementContents {
        key: StatementKey {
            account: evidence.account.found()?.clone(),
            currency,
            period: *evidence.period.found()?,
        },
        opening_balance: *evidence.opening_balance.found()?,
        closing_balance: *evidence.closing_balance.found()?,
        balance_date: *evidence.balance_date.found()?,
        transactions,
    })
}

impl PostedTransaction {
    fn from_row(
        transaction: &Transaction,
        is_posting_date_proven: bool,
        missing: MissingPostingDates,
    ) -> Option<Self> {
        let posting_date = transaction.posting_date();
        let transacted = transaction
            .transaction_date()
            .or(posting_date.filter(|_| !is_posting_date_proven));
        let posted = posting_date
            .filter(|_| is_posting_date_proven)
            .or(match missing {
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

impl fmt::Debug for StatementContents {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StatementContents")
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for StatementKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("StatementKey")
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
