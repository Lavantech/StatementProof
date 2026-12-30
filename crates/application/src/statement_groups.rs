use std::collections::BTreeSet;

use statementproof_domain::{ExtractionPlan, Fingerprint, ReviewReason, SourceFormat};

use crate::statement_matching::is_most;
use crate::{
    MatchCertainty, ParsedStatement, SourceContent, SourceFile, SourceSet, StatementEvidence,
    StatementFile, StatementMatch, StatementProblem, UnknownColumns, match_statements,
    plan_extraction,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementGroup {
    pub plan: ExtractionPlan,
    pub sources: Vec<SourceFile>,
}

impl StatementGroup {
    #[must_use]
    pub fn source_set(&self) -> SourceSet {
        self.sources
            .iter()
            .map(|source| source.fingerprint)
            .collect()
    }

    pub(crate) fn pdf(&self) -> Option<(&Fingerprint, &StatementEvidence)> {
        self.sources
            .iter()
            .find_map(|source| match &source.content {
                SourceContent::Pdf(Ok(evidence)) => Some((&source.fingerprint, evidence)),
                _ => None,
            })
    }

    #[must_use]
    pub fn unknown_columns(&self) -> Option<&UnknownColumns> {
        self.sources
            .iter()
            .find_map(|source| match &source.content {
                SourceContent::Csv(Err(StatementProblem::UnknownColumns(columns))) => Some(columns),
                _ => None,
            })
    }
}

pub(crate) fn group_by_content(
    sources: &[SourceFile],
    unread_amounts: &[BTreeSet<u64>],
) -> Vec<StatementGroup> {
    let (csv_positions, statements): (Vec<usize>, Vec<&ParsedStatement>) = sources
        .iter()
        .enumerate()
        .filter_map(|(position, source)| Some((position, source.content.statement()?)))
        .unzip();
    let (pdf_positions, evidence): (Vec<usize>, Vec<&StatementEvidence>) = sources
        .iter()
        .enumerate()
        .filter_map(|(position, source)| Some((position, source.content.evidence()?)))
        .unzip();
    let matches = match_statements(&statements, &evidence);

    let mut groups: Vec<StatementGroup> = matches
        .iter()
        .map(|matched| {
            let csvs = matched
                .csvs
                .iter()
                .filter_map(|csv| csv_positions.get(*csv));
            let pdfs = matched
                .pdfs
                .iter()
                .filter_map(|pdf| pdf_positions.get(*pdf));
            let mut sources: Vec<SourceFile> = csvs
                .chain(pdfs)
                .filter_map(|position| sources.get(*position).cloned())
                .collect();
            sources.sort_by(|left, right| left.file.cmp(&right.file));
            let is_its_csv_unread = sources
                .iter()
                .filter_map(|source| source.content.evidence())
                .any(|evidence| {
                    unread_amounts
                        .iter()
                        .any(|amounts| may_list_the_same_entries(amounts, evidence))
                });
            StatementGroup {
                plan: plan_match(matched, is_its_csv_unread),
                sources,
            }
        })
        .collect();
    groups.extend(sources.iter().filter_map(|source| {
        Some(StatementGroup {
            plan: plan_unread(&source.content)?,
            sources: vec![source.clone()],
        })
    }));
    groups.sort_by_key(|group| -> Vec<StatementFile> {
        let files = group.sources.iter().map(|source| source.file.clone());
        files.collect()
    });
    groups
}

fn may_list_the_same_entries(amounts: &BTreeSet<u64>, evidence: &StatementEvidence) -> bool {
    let entries = &evidence.entries;
    let shared = entries
        .iter()
        .filter(|entry| amounts.contains(&entry.printed_cents.unsigned_abs()))
        .count();
    if entries.is_empty() {
        !amounts.is_empty()
    } else {
        is_most(shared, entries.len())
    }
}

fn plan_unread(content: &SourceContent) -> Option<ExtractionPlan> {
    match content {
        SourceContent::Csv(Ok(_))
        | SourceContent::CsvInEitherDirection { .. }
        | SourceContent::Pdf(Ok(_)) => None,
        SourceContent::Csv(Err(_)) | SourceContent::Pdf(Err(_)) => {
            Some(ExtractionPlan::Review(ReviewReason::UnreadableSource))
        }
        SourceContent::NoReader(format) => Some(plan_extraction(&[*format])),
    }
}

fn plan_match(matched: &StatementMatch, is_its_csv_unread: bool) -> ExtractionPlan {
    if matched.certainty == MatchCertainty::Unclear {
        return ExtractionPlan::Review(ReviewReason::AmbiguousSources);
    }
    let formats: Vec<SourceFormat> = matched
        .csvs
        .iter()
        .map(|_| SourceFormat::Csv)
        .chain(matched.pdfs.iter().map(|_| SourceFormat::Pdf))
        .collect();
    match plan_extraction(&formats) {
        ExtractionPlan::PdfOnly if is_its_csv_unread => {
            ExtractionPlan::Review(ReviewReason::PossibleCsvNotRead)
        }
        plan => plan,
    }
}
