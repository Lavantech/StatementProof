use std::collections::BTreeMap;

use statementproof_domain::Fingerprint;

use crate::{
    EvidenceMemory, EvidenceProblem, EvidenceReader, RefusedFile, StatementEvidence, StatementFile,
    StatementSource, TooManyFiles,
};

#[derive(Debug, Clone)]
pub struct StatementIntake {
    pub statements: Vec<StatementPdf>,
    pub duplicates: Vec<DuplicateFile>,
    pub refused: Vec<RefusedFile>,
    pub other_files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementPdf {
    pub file: StatementFile,
    pub fingerprint: Fingerprint,
    pub evidence: Result<StatementEvidence, EvidenceProblem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateFile {
    pub file: StatementFile,
    pub same_as: StatementFile,
}

impl StatementIntake {
    pub(crate) fn statement(&self, pdf: &Fingerprint) -> Option<&StatementPdf> {
        self.statements
            .iter()
            .find(|statement| statement.fingerprint == *pdf)
    }
}

pub fn take_in_statements(
    source: &dyn StatementSource,
    reader: &dyn EvidenceReader,
    already_read: &EvidenceMemory,
) -> Result<StatementIntake, TooManyFiles> {
    let listing = source.list()?;
    let mut files = listing.files;
    files.sort();
    let mut refused = listing.refused;
    let mut duplicates = Vec::new();
    let mut originals: BTreeMap<Fingerprint, StatementFile> = BTreeMap::new();
    let mut statements = Vec::new();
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
        statements.push(StatementPdf {
            file,
            fingerprint: document.fingerprint,
            evidence: already_read.recall(document.fingerprint, || {
                reader.read_evidence(&document.bytes)
            }),
        });
    }
    already_read.forget_unless(|fingerprint| originals.contains_key(fingerprint));
    refused.sort_by(|left, right| left.file.cmp(&right.file));

    Ok(StatementIntake {
        statements,
        duplicates,
        refused,
        other_files: listing.other_files,
    })
}
