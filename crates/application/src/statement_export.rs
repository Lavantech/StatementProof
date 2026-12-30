use std::collections::BTreeSet;

use crate::{
    ExportFormat, FormatTools, Outbox, OutboxProblem, PostedTransaction, PublishedFile,
    RecordedStatement, StatementContents, StatementHistory, StatementKey, StoreProblem,
    UnreadableExport, UnwritableExport, VerifiedStatement,
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportProblem {
    DetailsForgotten,
    DoesNotFitTheFormat,
    FileUnreadable,
    FileDiffers,
    NotPublished(OutboxProblem),
    NotRecorded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementExport {
    pub key: StatementKey,
    pub format: ExportFormat,
    pub result: Result<ExportedFile, ExportProblem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFile {
    pub file: PublishedFile,
    pub transactions: usize,
}

impl VerifiedStatement {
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
    formats: &[FormatTools<'_>],
    outbox: &dyn Outbox,
) -> Result<Vec<StatementExport>, StoreProblem> {
    let mut exports = Vec::new();
    for recorded in history.statements()? {
        for tools in formats {
            let positions = match scope {
                ExportScope::Everything => recorded.positions(),
                ExportScope::NewAndCorrected => recorded.not_exported_as(tools.format),
            };
            if scope == ExportScope::NewAndCorrected && positions.is_empty() {
                continue;
            }
            let revision = &recorded.revision;
            let result =
                export_recorded(&recorded, &positions, tools, outbox).and_then(|exported| {
                    history
                        .record_export(revision, tools.format, &positions, &exported.file)
                        .map(|()| exported)
                        .map_err(|_| ExportProblem::NotRecorded)
                });
            exports.push(StatementExport {
                key: recorded.revision.key.clone(),
                format: tools.format,
                result,
            });
        }
    }
    Ok(exports)
}

fn export_recorded(
    recorded: &RecordedStatement,
    positions: &BTreeSet<usize>,
    tools: &FormatTools<'_>,
    outbox: &dyn Outbox,
) -> Result<ExportedFile, ExportProblem> {
    let statement = recorded
        .details
        .as_ref()
        .ok_or(ExportProblem::DetailsForgotten)?;
    let export = statement.export_only(positions);
    let file = write_checked(&export, tools)?;
    let key = &recorded.revision.key;
    let name = format!(
        "card-{}-{}",
        key.account.last_digits(),
        export.statement.balance_date
    );
    let file = outbox
        .publish(&name, tools.format.code(), &file)
        .map_err(ExportProblem::NotPublished)?;
    Ok(ExportedFile {
        file,
        transactions: positions.len(),
    })
}

fn write_checked(
    export: &VerifiedExport<'_>,
    tools: &FormatTools<'_>,
) -> Result<Vec<u8>, ExportProblem> {
    let file = tools
        .writer
        .write(export)
        .map_err(|UnwritableExport| ExportProblem::DoesNotFitTheFormat)?;
    let read_back = tools
        .reader
        .read(&file)
        .map_err(|UnreadableExport| ExportProblem::FileUnreadable)?;
    if read_back.hold_exactly(export) {
        Ok(file)
    } else {
        Err(ExportProblem::FileDiffers)
    }
}
