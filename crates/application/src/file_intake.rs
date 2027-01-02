use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use rayon::iter::{IntoParallelIterator, ParallelIterator};
use statementproof_domain::Fingerprint;

use crate::{
    EvidenceMemory, EvidenceProblem, EvidenceReader, RefusedFile, StatementEvidence, StatementFile,
    StatementKey, StatementSource, TooManyFiles,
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
    pub evidence: Result<Arc<StatementEvidence>, NoEvidence>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoEvidence {
    AlreadyRecorded(StatementKey),
    Problem(EvidenceProblem),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateFile {
    pub file: StatementFile,
    pub same_as: StatementFile,
}

impl StatementPdf {
    #[must_use]
    pub fn waits_for_its_scan(&self) -> bool {
        self.evidence == Err(NoEvidence::Problem(EvidenceProblem::ScanWaiting))
    }
}

impl StatementIntake {
    #[must_use]
    pub fn recorded(&self) -> BTreeSet<&StatementKey> {
        let recorded = self
            .statements
            .iter()
            .filter_map(|pdf| match &pdf.evidence {
                Err(NoEvidence::AlreadyRecorded(key)) => Some(key),
                _ => None,
            });
        recorded.collect()
    }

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
    recorded: &BTreeMap<Fingerprint, StatementKey>,
) -> Result<StatementIntake, TooManyFiles> {
    let listing = source.list()?;
    let mut files = listing.files;
    files.sort();
    let read = |file| {
        let document = source.read(&file);
        let evidence = document.map(|document| {
            let fingerprint = document.fingerprint;
            let evidence = match recorded.get(&fingerprint) {
                Some(key) => Err(NoEvidence::AlreadyRecorded(key.clone())),
                None => already_read
                    .recall(fingerprint, || reader.read_evidence(&document.bytes))
                    .map_err(NoEvidence::Problem),
            };
            (fingerprint, evidence)
        });
        (file, evidence)
    };
    let read: Vec<_> = files.into_par_iter().map(read).collect();

    let mut refused = listing.refused;
    let mut duplicates = Vec::new();
    let mut originals: BTreeMap<Fingerprint, StatementFile> = BTreeMap::new();
    let mut statements = Vec::with_capacity(read.len());
    for (file, read) in read {
        let (fingerprint, evidence) = match read {
            Ok(read) => read,
            Err(problem) => {
                refused.push(RefusedFile { file, problem });
                continue;
            }
        };
        match originals.entry(fingerprint) {
            Entry::Occupied(original) => duplicates.push(DuplicateFile {
                file,
                same_as: original.get().clone(),
            }),
            Entry::Vacant(original) => {
                original.insert(file.clone());
                statements.push(StatementPdf {
                    file,
                    fingerprint,
                    evidence,
                });
            }
        }
    }
    already_read.forget_unless(|fingerprint| {
        originals.contains_key(fingerprint) && !recorded.contains_key(fingerprint)
    });
    refused.sort_by(|left, right| left.file.cmp(&right.file));

    Ok(StatementIntake {
        statements,
        duplicates,
        refused,
        other_files: listing.other_files,
    })
}
