use std::fmt;

use syncengine_domain::{Date, Fingerprint};

use crate::{ExportBlocker, MissingPostingDates, ParsedStatement, StatementEvidence};
use crate::{PostedTransaction, VerifiedStatement};

pub trait ExportWriter {
    fn write(&self, statement: &VerifiedStatement) -> Vec<u8>;

    fn file_extension(&self) -> &'static str;
}

pub trait ExportReader {
    fn read(&self, file: &[u8]) -> Result<ExportedStatement, UnreadableExport>;
}

pub trait Outbox {
    fn publish(
        &self,
        name: &str,
        extension: &str,
        content: &[u8],
    ) -> Result<PublishedFile, OutboxProblem>;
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
pub struct ExportedTransaction {
    pub posted: Date,
    pub transacted: Option<Date>,
    pub cents: i64,
    pub description: String,
    pub bank_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnreadableExport;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutboxProblem {
    NameTaken,
    Unwritable,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PublishedFile {
    pub name: String,
    pub fingerprint: Fingerprint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportProblem {
    Blocked(Vec<ExportBlocker>),
    FileUnreadable,
    FileDiffers,
    NotPublished(OutboxProblem),
}

pub struct ExportTools<'a> {
    pub writer: &'a dyn ExportWriter,
    pub reader: &'a dyn ExportReader,
    pub outbox: &'a dyn Outbox,
}

pub fn export_statement(
    statement: &ParsedStatement,
    evidence: &StatementEvidence,
    missing_posting_dates: MissingPostingDates,
    tools: &ExportTools<'_>,
) -> Result<PublishedFile, ExportProblem> {
    let verified = VerifiedStatement::verify(statement, evidence, missing_posting_dates)
        .map_err(ExportProblem::Blocked)?;
    let file = tools.writer.write(&verified);
    let read_back = tools
        .reader
        .read(&file)
        .map_err(|UnreadableExport| ExportProblem::FileUnreadable)?;
    if read_back != ExportedStatement::expected_from(&verified) {
        return Err(ExportProblem::FileDiffers);
    }
    let name = format!(
        "card-{}-{}",
        verified.account().last_digits(),
        verified.balance_date()
    );
    tools
        .outbox
        .publish(&name, tools.writer.file_extension(), &file)
        .map_err(ExportProblem::NotPublished)
}

impl ExportedStatement {
    fn expected_from(verified: &VerifiedStatement) -> Self {
        Self {
            account_digits: verified.account().last_digits().to_owned(),
            currency: verified.currency().code().to_owned(),
            first_day: verified.period().first(),
            last_day: verified.period().last(),
            balance_cents: verified.closing_balance().cents().saturating_neg(),
            balance_date: verified.balance_date(),
            transactions: verified
                .transactions()
                .iter()
                .map(ExportedTransaction::expected_from)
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

impl fmt::Debug for PublishedFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PublishedFile")
            .field("fingerprint", &self.fingerprint)
            .finish_non_exhaustive()
    }
}
