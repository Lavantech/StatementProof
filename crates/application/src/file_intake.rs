use std::collections::{BTreeMap, BTreeSet};

use statementproof_domain::{ExtractionPlan, Fingerprint, ReviewReason, SourceFormat};

use crate::statement_matching::is_most;
use crate::{
    ConfirmedFacts, Document, EvidenceProblem, EvidenceReader, FormatDetector, MatchCertainty,
    ParsedStatement, RefusedFile, StatementEvidence, StatementFile, StatementMatch,
    StatementParser, StatementProblem, StatementSource, TooManyFiles, match_statements,
    plan_extraction,
};

pub struct StatementReaders<'a> {
    pub detectors: &'a [&'a dyn FormatDetector],
    pub csv: &'a dyn StatementParser,
    pub pdf: &'a dyn EvidenceReader,
}

#[derive(Debug, Clone)]
pub struct StatementIntake {
    pub groups: Vec<StatementGroup>,
    pub duplicates: Vec<DuplicateFile>,
    pub refused: Vec<RefusedFile>,
    pub other_files: usize,
}

#[derive(Debug, Clone)]
pub struct StatementGroup {
    pub plan: ExtractionPlan,
    pub sources: Vec<SourceFile>,
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub file: StatementFile,
    pub fingerprint: Fingerprint,
    pub content: SourceContent,
}

#[derive(Debug, Clone)]
pub enum SourceContent {
    Csv(Result<ParsedStatement, StatementProblem>),
    Pdf(Result<StatementEvidence, EvidenceProblem>),
    NoReader(SourceFormat),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateFile {
    pub file: StatementFile,
    pub same_as: StatementFile,
}

impl SourceContent {
    #[must_use]
    pub fn statement(&self) -> Option<&ParsedStatement> {
        match self {
            Self::Csv(statement) => statement.as_ref().ok(),
            Self::Pdf(_) | Self::NoReader(_) => None,
        }
    }

    #[must_use]
    pub fn evidence(&self) -> Option<&StatementEvidence> {
        match self {
            Self::Pdf(evidence) => evidence.as_ref().ok(),
            Self::Csv(_) | Self::NoReader(_) => None,
        }
    }
}

pub fn take_in_statements(
    source: &dyn StatementSource,
    readers: &StatementReaders<'_>,
    confirmed: &BTreeMap<Fingerprint, ConfirmedFacts>,
) -> Result<StatementIntake, TooManyFiles> {
    let listing = source.list()?;
    let mut files = listing.files;
    files.sort();
    let mut refused = listing.refused;
    let mut duplicates = Vec::new();
    let mut originals: BTreeMap<Fingerprint, StatementFile> = BTreeMap::new();
    let mut sources = Vec::new();
    let mut unread_amounts = Vec::new();
    for file in files {
        let document = match source.read(&file) {
            Ok(document) => document,
            Err(problem) => {
                refused.push(RefusedFile { file, problem });
                continue;
            }
        };
        if let Some(original) = originals.get(&document.fingerprint) {
            duplicates.push(DuplicateFile {
                file,
                same_as: original.clone(),
            });
            continue;
        }
        originals.insert(document.fingerprint, file.clone());
        let source = SourceFile {
            file,
            fingerprint: document.fingerprint,
            content: read_content(&document, readers, confirmed),
        };
        if may_be_an_unread_csv(&source) {
            unread_amounts.push(readers.csv.amounts_in(&document.bytes));
        }
        sources.push(source);
    }
    refused.sort_by(|left, right| left.file.cmp(&right.file));

    Ok(StatementIntake {
        groups: group_by_content(&sources, &unread_amounts),
        duplicates,
        refused,
        other_files: listing.other_files,
    })
}

fn read_content(
    document: &Document,
    readers: &StatementReaders<'_>,
    confirmed: &BTreeMap<Fingerprint, ConfirmedFacts>,
) -> SourceContent {
    let format = readers
        .detectors
        .iter()
        .map(|detector| detector.detect(&document.bytes))
        .find(|format| *format != SourceFormat::Unknown)
        .unwrap_or(SourceFormat::Unknown);
    match format {
        SourceFormat::Csv => {
            let facts = confirmed
                .get(&document.fingerprint)
                .cloned()
                .unwrap_or_default();
            SourceContent::Csv(readers.csv.parse(&document.bytes, &facts))
        }
        SourceFormat::Pdf => SourceContent::Pdf(readers.pdf.read_evidence(&document.bytes)),
        SourceFormat::Xlsx | SourceFormat::Unknown => SourceContent::NoReader(format),
    }
}

fn may_be_an_unread_csv(source: &SourceFile) -> bool {
    match &source.content {
        SourceContent::Csv(Ok(statement)) => statement.is_unreadable(),
        SourceContent::Csv(Err(_)) | SourceContent::NoReader(_) => true,
        SourceContent::Pdf(_) => false,
    }
}

fn group_by_content(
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
        SourceContent::Csv(Ok(_)) | SourceContent::Pdf(Ok(_)) => None,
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
