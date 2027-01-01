use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use statementproof_domain::{Date, StatementPeriod};

use crate::{ExportFormat, ExportScope, FileState, RecordedStatement};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EarlierExports<'a> {
    pub format: ExportFormat,
    pub folder: Option<&'a Path>,
    pub statements: usize,
    pub first_day: Date,
    pub last_day: Date,
}

#[must_use]
pub fn find_earlier_exports<'a>(
    scope: ExportScope,
    recorded: &'a [RecordedStatement],
    formats: &BTreeSet<ExportFormat>,
) -> Vec<EarlierExports<'a>> {
    if scope == ExportScope::Everything {
        return Vec::new();
    }
    let mut found: BTreeMap<_, Vec<StatementPeriod>> = BTreeMap::new();
    for statement in recorded {
        for place in complete_exports(statement, formats) {
            let periods = found.entry(place).or_default();
            periods.push(statement.revision.key.period);
        }
    }
    let groups = found.into_iter().filter_map(|((format, folder), periods)| {
        Some(EarlierExports {
            format,
            folder,
            statements: periods.len(),
            first_day: periods.iter().map(|period| period.first()).min()?,
            last_day: periods.iter().map(|period| period.last()).max()?,
        })
    });
    groups.collect()
}

fn complete_exports<'a>(
    statement: &'a RecordedStatement,
    formats: &BTreeSet<ExportFormat>,
) -> BTreeSet<(ExportFormat, Option<&'a Path>)> {
    statement
        .exports
        .iter()
        .filter(|export| export.state == FileState::Exists && formats.contains(&export.format))
        .filter(|export| statement.not_exported_as(export.format).is_empty())
        .map(|export| (export.format, export.folder.as_deref()))
        .collect()
}
