use std::collections::{BTreeMap, BTreeSet};

use rayon::iter::{IntoParallelRefIterator, ParallelIterator};

use crate::{
    ExportFiles, ExportFormat, Outbox, OutboxProblem, PostedTransaction, PublishedFile,
    RecordedStatement, StatementContents, StatementHistory, StatementKey, StoreProblem,
    VerifiedStatement,
};

const MOST_FILES_IN_MEMORY: usize = 256;

type Details = Result<Option<VerifiedStatement>, StoreProblem>;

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
    DetailsUnreadable,
    DoesNotFitTheFormat,
    FileUnreadable,
    FileDiffers,
    NotPublished(OutboxProblem),
    NotRecorded,
}

#[derive(Debug, Clone)]
struct WantedExport<'a> {
    recorded: &'a RecordedStatement,
    format: ExportFormat,
    positions: BTreeSet<usize>,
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
    pub replaces_missing_file: bool,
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

#[must_use]
pub fn has_something_to_export(
    scope: ExportScope,
    recorded: &[RecordedStatement],
    formats: &BTreeSet<ExportFormat>,
) -> bool {
    !wanted_exports(scope, recorded, formats).is_empty()
}

fn wanted_exports<'a>(
    scope: ExportScope,
    recorded: &'a [RecordedStatement],
    formats: &BTreeSet<ExportFormat>,
) -> Vec<WantedExport<'a>> {
    let mut wanted = Vec::new();
    for recorded in recorded {
        for &format in formats {
            let positions = match scope {
                ExportScope::Everything => recorded.positions(),
                ExportScope::NewAndCorrected => recorded.not_exported_as(format),
            };
            if scope == ExportScope::NewAndCorrected && positions.is_empty() {
                continue;
            }
            wanted.push(WantedExport {
                recorded,
                format,
                positions,
            });
        }
    }
    wanted
}

pub fn export_statements(
    scope: ExportScope,
    recorded: &[RecordedStatement],
    history: &mut impl StatementHistory,
    formats: &BTreeSet<ExportFormat>,
    files: &dyn ExportFiles,
    outbox: &dyn Outbox,
) -> Vec<StatementExport> {
    let wanted = wanted_exports(scope, recorded, formats);
    let written: Vec<_> = wanted
        .chunks(MOST_FILES_IN_MEMORY)
        .flat_map(|wanted| write_files(wanted, history, files, outbox))
        .collect();
    let kept = outbox
        .keep_published_files()
        .map_err(ExportProblem::NotPublished);

    written
        .into_iter()
        .zip(wanted)
        .map(|(written, wanted)| {
            let revision = &wanted.recorded.revision;
            let result = written.and_then(|exported| {
                kept?;
                history
                    .record_export(revision, wanted.format, &wanted.positions, &exported.file)
                    .map(|()| exported)
                    .map_err(|_| ExportProblem::NotRecorded)
            });
            StatementExport {
                key: revision.key.clone(),
                format: wanted.format,
                result,
            }
        })
        .collect()
}

fn write_files(
    wanted: &[WantedExport<'_>],
    history: &impl StatementHistory,
    files: &dyn ExportFiles,
    outbox: &dyn Outbox,
) -> Vec<Result<ExportedFile, ExportProblem>> {
    let mut details: BTreeMap<&StatementKey, Details> = BTreeMap::new();
    for WantedExport { recorded, .. } in wanted {
        let revision = &recorded.revision;
        details
            .entry(&revision.key)
            .or_insert_with(|| history.details(revision));
    }
    wanted
        .par_iter()
        .map(|wanted| {
            let statement = details
                .get(&wanted.recorded.revision.key)
                .and_then(|details| details.as_ref().ok())
                .ok_or(ExportProblem::DetailsUnreadable)?
                .as_ref()
                .ok_or(ExportProblem::DetailsForgotten)?;
            write_file(wanted, statement, files, outbox)
        })
        .collect()
}

fn write_file(
    wanted: &WantedExport<'_>,
    statement: &VerifiedStatement,
    files: &dyn ExportFiles,
    outbox: &dyn Outbox,
) -> Result<ExportedFile, ExportProblem> {
    let WantedExport {
        recorded,
        format,
        positions,
    } = wanted;
    let export = statement.export_only(positions);
    let file = write_checked(&export, *format, files)?;
    let key = &recorded.revision.key;
    let name = format!(
        "card-{}-{}",
        key.account.last_digits(),
        export.statement.balance_date
    );
    let file = outbox
        .publish(&name, format.code(), &file)
        .map_err(ExportProblem::NotPublished)?;
    Ok(ExportedFile {
        file,
        transactions: positions.len(),
        replaces_missing_file: recorded.is_missing_a_file(*format),
    })
}

fn write_checked(
    export: &VerifiedExport<'_>,
    format: ExportFormat,
    files: &dyn ExportFiles,
) -> Result<Vec<u8>, ExportProblem> {
    let file = files
        .write(format, export)
        .ok_or(ExportProblem::DoesNotFitTheFormat)?;
    let read_back = files
        .read(format, &file)
        .ok_or(ExportProblem::FileUnreadable)?;
    if read_back.hold_exactly(export) {
        Ok(file)
    } else {
        Err(ExportProblem::FileDiffers)
    }
}
