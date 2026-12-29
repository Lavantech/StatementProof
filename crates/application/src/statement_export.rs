use std::collections::BTreeSet;
use std::fmt;

use statementproof_domain::{Date, Fingerprint};

use crate::{
    PostedTransaction, RecordedDetails, RecordedStatement, StatementContents, StatementHistory,
    StatementKey, StoreProblem, VerifiedStatement,
};

pub trait ExportWriter {
    fn write(&self, export: &VerifiedExport<'_>) -> Vec<u8>;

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

#[derive(Debug, Clone)]
pub struct VerifiedExport<'a> {
    statement: &'a StatementContents,
    transactions: Vec<&'a PostedTransaction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportScope {
    Everything,
    NewAndCorrected,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportProblem {
    DetailsForgotten,
    FileUnreadable,
    FileDiffers,
    NotPublished(OutboxProblem),
}

pub struct ExportTools<'a> {
    pub writer: &'a dyn ExportWriter,
    pub reader: &'a dyn ExportReader,
    pub outbox: &'a dyn Outbox,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementExport {
    pub key: StatementKey,
    pub result: Result<ExportedFile, ExportProblem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFile {
    pub file: PublishedFile,
    pub transactions: usize,
}

impl VerifiedStatement {
    #[must_use]
    pub fn export_everything(&self) -> VerifiedExport<'_> {
        let statement = self.contents();
        VerifiedExport {
            statement,
            transactions: statement.transactions.iter().collect(),
        }
    }

    #[must_use]
    pub fn export_only(&self, positions: &BTreeSet<usize>) -> VerifiedExport<'_> {
        let statement = self.contents();
        let chosen = statement
            .transactions
            .iter()
            .enumerate()
            .filter(|(position, _)| positions.contains(position))
            .map(|(_, transaction)| transaction);
        VerifiedExport {
            statement,
            transactions: chosen.collect(),
        }
    }
}

impl<'a> VerifiedExport<'a> {
    #[must_use]
    pub fn statement(&self) -> &'a StatementContents {
        self.statement
    }

    #[must_use]
    pub fn transactions(&self) -> &[&'a PostedTransaction] {
        &self.transactions
    }
}

pub fn export_statements(
    scope: ExportScope,
    history: &mut impl StatementHistory,
    tools: &ExportTools<'_>,
) -> Result<Vec<StatementExport>, StoreProblem> {
    let mut exports = Vec::new();
    for recorded in history.statements()? {
        let result = match export_recorded(&recorded, scope, tools) {
            Ok(None) => continue,
            Ok(Some((positions, file))) => {
                history.record_export(&recorded.revision, &positions, &file)?;
                Ok(ExportedFile {
                    file,
                    transactions: positions.len(),
                })
            }
            Err(problem) => Err(problem),
        };
        exports.push(StatementExport {
            key: recorded.revision.key,
            result,
        });
    }
    Ok(exports)
}

fn export_recorded(
    recorded: &RecordedStatement,
    scope: ExportScope,
    tools: &ExportTools<'_>,
) -> Result<Option<(BTreeSet<usize>, PublishedFile)>, ExportProblem> {
    let (positions, export) = match (scope, &recorded.details) {
        (ExportScope::Everything, None) => return Err(ExportProblem::DetailsForgotten),
        (ExportScope::NewAndCorrected, None) => return Ok(None),
        (ExportScope::Everything, Some(RecordedDetails { statement, .. })) => (
            (0..statement.contents().transactions.len()).collect(),
            statement.export_everything(),
        ),
        (
            ExportScope::NewAndCorrected,
            Some(RecordedDetails {
                statement,
                not_exported,
            }),
        ) => {
            if not_exported.is_empty() {
                return Ok(None);
            }
            (not_exported.clone(), statement.export_only(not_exported))
        }
    };
    let file = publish_export(&export, tools)?;
    Ok(Some((positions, file)))
}

fn publish_export(
    export: &VerifiedExport<'_>,
    tools: &ExportTools<'_>,
) -> Result<PublishedFile, ExportProblem> {
    let file = tools.writer.write(export);
    let read_back = tools
        .reader
        .read(&file)
        .map_err(|UnreadableExport| ExportProblem::FileUnreadable)?;
    if read_back != ExportedStatement::expected_from(export) {
        return Err(ExportProblem::FileDiffers);
    }
    let name = format!(
        "card-{}-{}",
        export.statement.key.account.last_digits(),
        export.statement.balance_date
    );
    tools
        .outbox
        .publish(&name, tools.writer.file_extension(), &file)
        .map_err(ExportProblem::NotPublished)
}

impl ExportedStatement {
    fn expected_from(export: &VerifiedExport<'_>) -> Self {
        let statement = export.statement;
        Self {
            account_digits: statement.key.account.last_digits().to_owned(),
            currency: statement.key.currency.code().to_owned(),
            first_day: statement.key.period.first(),
            last_day: statement.key.period.last(),
            balance_cents: statement.closing_balance.cents().saturating_neg(),
            balance_date: statement.balance_date,
            transactions: export
                .transactions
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

impl fmt::Debug for PublishedFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PublishedFile")
            .field("fingerprint", &self.fingerprint)
            .finish_non_exhaustive()
    }
}
