use std::collections::BTreeMap;

use statementproof_domain::{Fingerprint, SourceFormat, SourceSign};

use crate::{
    ConfirmedFacts, Document, EvidenceProblem, ParsedStatement, StatementEvidence, StatementFile,
    StatementParser, StatementProblem, StatementReaders,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub file: StatementFile,
    pub fingerprint: Fingerprint,
    pub content: SourceContent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceContent {
    Csv(Result<ParsedStatement, StatementProblem>),
    CsvInEitherDirection {
        purchases_positive: ParsedStatement,
        purchases_negative: ParsedStatement,
    },
    Pdf(Result<StatementEvidence, EvidenceProblem>),
    NoReader(SourceFormat),
}

impl SourceContent {
    #[must_use]
    pub fn statement(&self) -> Option<&ParsedStatement> {
        match self {
            Self::Csv(statement) => statement.as_ref().ok(),
            Self::CsvInEitherDirection {
                purchases_positive,
                purchases_negative,
            } => [purchases_positive, purchases_negative]
                .into_iter()
                .min_by_key(|statement| statement.unread_rows()),
            Self::Pdf(_) | Self::NoReader(_) => None,
        }
    }

    pub(crate) fn readings(&self, answered: Option<SourceSign>) -> Vec<&ParsedStatement> {
        match (self, answered) {
            (
                Self::CsvInEitherDirection {
                    purchases_positive,
                    purchases_negative,
                },
                None,
            ) => vec![purchases_positive, purchases_negative],
            (
                Self::CsvInEitherDirection {
                    purchases_positive, ..
                },
                Some(SourceSign::PurchasesPositive),
            ) => vec![purchases_positive],
            (
                Self::CsvInEitherDirection {
                    purchases_negative, ..
                },
                Some(SourceSign::PurchasesNegative),
            ) => vec![purchases_negative],
            _ => self.statement().into_iter().collect(),
        }
    }

    #[must_use]
    pub fn evidence(&self) -> Option<&StatementEvidence> {
        match self {
            Self::Pdf(evidence) => evidence.as_ref().ok(),
            Self::Csv(_) | Self::CsvInEitherDirection { .. } | Self::NoReader(_) => None,
        }
    }
}

pub(crate) fn read_content(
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
            read_csv(&document.bytes, readers.csv, &facts)
        }
        SourceFormat::Pdf => {
            SourceContent::Pdf(readers.already_read.recall(document.fingerprint, || {
                readers.pdf.read_evidence(&document.bytes)
            }))
        }
        SourceFormat::Xlsx | SourceFormat::Unknown => SourceContent::NoReader(format),
    }
}

fn read_csv(bytes: &[u8], parser: &dyn StatementParser, facts: &ConfirmedFacts) -> SourceContent {
    let read = |source_sign| {
        let facts = ConfirmedFacts {
            source_sign,
            ..facts.clone()
        };
        parser.parse(bytes, &facts)
    };
    let as_written = read(facts.source_sign);
    if as_written != Err(StatementProblem::DirectionUnknown) {
        return SourceContent::Csv(as_written);
    }
    let positive = read(Some(SourceSign::PurchasesPositive));
    let negative = read(Some(SourceSign::PurchasesNegative));
    match (positive, negative) {
        (Ok(purchases_positive), Ok(purchases_negative)) => SourceContent::CsvInEitherDirection {
            purchases_positive,
            purchases_negative,
        },
        (Err(problem), _) | (_, Err(problem)) => SourceContent::Csv(Err(problem)),
    }
}
