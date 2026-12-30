use std::collections::BTreeMap;

use statementproof_domain::Fingerprint;

use crate::source_content::read_content;
use crate::statement_groups::group_by_content;
use crate::{
    ConfirmedFacts, EvidenceMemory, EvidenceReader, FormatDetector, ParsedStatement, RefusedFile,
    SourceContent, SourceFile, StatementFile, StatementGroup, StatementParser, StatementSource,
    TooManyFiles,
};

pub struct StatementReaders<'a> {
    pub detectors: &'a [&'a dyn FormatDetector],
    pub csv: &'a dyn StatementParser,
    pub pdf: &'a dyn EvidenceReader,
    pub already_read: &'a EvidenceMemory,
}

#[derive(Debug, Clone)]
pub struct StatementIntake {
    pub groups: Vec<StatementGroup>,
    pub duplicates: Vec<DuplicateFile>,
    pub refused: Vec<RefusedFile>,
    pub other_files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateFile {
    pub file: StatementFile,
    pub same_as: StatementFile,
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
    readers
        .already_read
        .forget_unless(|fingerprint| originals.contains_key(fingerprint));
    refused.sort_by(|left, right| left.file.cmp(&right.file));

    Ok(StatementIntake {
        groups: group_by_content(&sources, &unread_amounts),
        duplicates,
        refused,
        other_files: listing.other_files,
    })
}

fn may_be_an_unread_csv(source: &SourceFile) -> bool {
    match &source.content {
        SourceContent::Csv(Ok(_)) | SourceContent::CsvInEitherDirection { .. } => source
            .content
            .statement()
            .is_some_and(ParsedStatement::is_unreadable),
        SourceContent::Csv(Err(_)) | SourceContent::NoReader(_) => true,
        SourceContent::Pdf(_) => false,
    }
}
