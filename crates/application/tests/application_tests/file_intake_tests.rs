use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use statementproof_application::{
    ConfirmedFacts, Document, DuplicateFile, EvidenceMemory, EvidenceProblem, EvidenceReader,
    FileListing, FileProblem, FormatDetector, MissingFact, ParsedStatement, RefusedFile,
    RowProblem, SourceContent, StatementEvidence, StatementFile, StatementGroup, StatementIntake,
    StatementParser, StatementProblem, StatementReaders, StatementSource, TooManyFiles,
    take_in_statements,
};
use statementproof_domain::ExtractionPlan::{self, PdfOnly, Review};
use statementproof_domain::ReviewReason::{
    AmbiguousSources, PossibleCsvNotRead, UnreadableSource, UnsupportedFormat,
};
use statementproof_domain::{Currency, Fingerprint, SourceFormat, SourceSign};

use crate::support::{Purchase, csv_with, csv_writing, march, pdf_between, pdf_with};

const CSV_ALONE: ExtractionPlan = ExtractionPlan::Csv {
    has_pdf_evidence: false,
};
const CSV_WITH_PDF: ExtractionPlan = ExtractionPlan::Csv {
    has_pdf_evidence: true,
};

struct InMemoryFiles<'a>(&'a [(&'a str, &'a str)]);

struct SyntheticReader;

#[derive(Default)]
struct CountingReader {
    readings: Cell<usize>,
}

fn file(name: &str) -> StatementFile {
    StatementFile::new(PathBuf::from("inbox"), PathBuf::from(name))
}

fn refused(name: &str, problem: FileProblem) -> RefusedFile {
    RefusedFile {
        file: file(name),
        problem,
    }
}

fn fingerprint(text: &str) -> Fingerprint {
    let mut padded = [0; 32];
    padded[..text.len()].copy_from_slice(text.as_bytes());
    Fingerprint::from_sha256(padded)
}

impl StatementSource for InMemoryFiles<'_> {
    fn list(&self) -> Result<FileListing, TooManyFiles> {
        let (outside, inside): (Vec<_>, Vec<_>) =
            self.0.iter().partition(|(_, text)| *text == "outside");
        Ok(FileListing {
            files: inside.into_iter().map(|(name, _)| file(name)).collect(),
            refused: outside
                .into_iter()
                .map(|(name, _)| refused(name, FileProblem::OutsideFolder))
                .collect(),
            other_files: 3,
        })
    }

    fn read(&self, wanted: &StatementFile) -> Result<Document, FileProblem> {
        let (_, text) = self
            .0
            .iter()
            .find(|(name, _)| file(name) == *wanted)
            .unwrap();
        if *text == "locked" {
            return Err(FileProblem::Unreadable);
        }
        Ok(Document {
            fingerprint: fingerprint(text),
            bytes: text.as_bytes().to_vec(),
        })
    }
}

fn pdf_covering(document: &[u8]) -> StatementEvidence {
    let purchases = purchases(document);
    match document {
        [b'p', b'd', b'f', b'1', ..] => pdf_between(1, 14, &purchases),
        [b'p', b'd', b'f', b'2', ..] => pdf_between(15, 31, &purchases),
        _ => pdf_with(&purchases),
    }
}

fn purchases(document: &[u8]) -> Vec<Purchase> {
    let text = str::from_utf8(document).unwrap();
    text.split_whitespace()
        .filter_map(|word| {
            let (day, cents) = word.split_once('=')?;
            Some((day.parse().unwrap(), cents.parse().unwrap()))
        })
        .collect()
}

impl FormatDetector for SyntheticReader {
    fn detect(&self, document: &[u8]) -> SourceFormat {
        match document.get(..3) {
            Some(b"csv") => SourceFormat::Csv,
            Some(b"pdf") => SourceFormat::Pdf,
            Some(b"xls") => SourceFormat::Xlsx,
            _ => SourceFormat::Unknown,
        }
    }
}

impl StatementParser for SyntheticReader {
    fn parse(
        &self,
        document: &[u8],
        confirmed: &ConfirmedFacts,
    ) -> Result<ParsedStatement, StatementProblem> {
        if document.starts_with(b"csv unclear") && confirmed.currency.is_none() {
            return Err(StatementProblem::NeedsConfirmation(vec![
                MissingFact::Currency,
            ]));
        }
        if document.starts_with(b"csv either way") && confirmed.source_sign.is_none() {
            return Err(StatementProblem::DirectionUnknown);
        }
        if document.starts_with(b"csv either way damaged") {
            return Err(StatementProblem::UnrecognizedLayout);
        }
        let mut statement = match confirmed.source_sign {
            Some(sign) => csv_writing(&purchases(document), sign),
            None => csv_with(&purchases(document)),
        };
        if document.starts_with(b"csv broken") {
            for row in &mut statement.rows {
                row.outcome = Err(RowProblem::InvalidAmount);
            }
        }
        Ok(statement)
    }

    fn amounts_in(&self, document: &[u8]) -> BTreeSet<u64> {
        purchases(document)
            .into_iter()
            .map(|(_, cents)| cents.unsigned_abs())
            .collect()
    }
}

impl EvidenceReader for SyntheticReader {
    fn read_evidence(&self, document: &[u8]) -> Result<StatementEvidence, EvidenceProblem> {
        if document.starts_with(b"pdf damaged") {
            return Err(EvidenceProblem::Damaged);
        }
        Ok(pdf_covering(document))
    }
}

impl EvidenceReader for CountingReader {
    fn read_evidence(&self, document: &[u8]) -> Result<StatementEvidence, EvidenceProblem> {
        self.readings.update(|readings| readings + 1);
        if document.starts_with(b"pdf slow") {
            return Err(EvidenceProblem::TookTooLong);
        }
        SyntheticReader.read_evidence(document)
    }
}

fn take_in_confirmed(
    files: &[(&str, &str)],
    confirmed: &BTreeMap<Fingerprint, ConfirmedFacts>,
) -> StatementIntake {
    let readers = StatementReaders {
        detectors: &[&SyntheticReader],
        csv: &SyntheticReader,
        pdf: &SyntheticReader,
        already_read: &EvidenceMemory::default(),
    };
    take_in_statements(&InMemoryFiles(files), &readers, confirmed).unwrap()
}

fn take_in(files: &[(&str, &str)]) -> StatementIntake {
    take_in_confirmed(files, &BTreeMap::new())
}

fn plans(intake: &StatementIntake) -> Vec<(Vec<String>, ExtractionPlan)> {
    let names = |group: &StatementGroup| {
        group
            .sources
            .iter()
            .map(|source| source.file.path().to_str().unwrap().to_owned())
            .collect()
    };
    intake
        .groups
        .iter()
        .map(|group| (names(group), group.plan))
        .collect()
}

fn group(names: &[&str], plan: ExtractionPlan) -> (Vec<String>, ExtractionPlan) {
    (names.iter().map(|name| (*name).to_owned()).collect(), plan)
}

#[test]
fn files_are_grouped_by_content_even_when_their_names_mislead() {
    let intake = take_in(&[
        ("march-card.csv", "csv 3=1250 9=335"),
        ("march-card.pdf", "pdf 4=777 8=9100"),
        ("scan-0042.pdf", "pdf 3=1250 9=335"),
        ("travel.csv", "csv 4=777 8=9100"),
    ]);

    assert_eq!(
        plans(&intake),
        [
            group(&["march-card.csv", "scan-0042.pdf"], CSV_WITH_PDF),
            group(&["march-card.pdf", "travel.csv"], CSV_WITH_PDF),
        ]
    );
    assert_eq!(intake.other_files, 3);
}

#[test]
fn a_missing_pdf_leaves_the_csv_on_its_own() {
    assert_eq!(
        plans(&take_in(&[("a.csv", "csv 3=1250 9=335")])),
        [group(&["a.csv"], CSV_ALONE)]
    );
}

#[test]
fn a_csv_and_a_pdf_of_different_accounts_are_planned_separately() {
    assert_eq!(
        plans(&take_in(&[
            ("a.csv", "csv 3=1250 9=335"),
            ("a.pdf", "pdf 4=777 8=9100"),
        ])),
        [group(&["a.csv"], CSV_ALONE), group(&["a.pdf"], PdfOnly)]
    );
}

#[test]
fn two_possible_matches_go_to_review_together() {
    assert_eq!(
        plans(&take_in(&[
            ("a.csv", "csv 3=1250 9=335"),
            ("a.pdf", "pdf 3=1250 9=335"),
            ("b.pdf", "pdf 3=1250 9=335 11=5"),
        ])),
        [group(
            &["a.csv", "a.pdf", "b.pdf"],
            Review(AmbiguousSources)
        )]
    );
}

#[test]
fn a_csv_over_two_statements_is_planned_once_for_each_pdf() {
    assert_eq!(
        plans(&take_in(&[
            ("a.pdf", "pdf2 20=700"),
            ("b.pdf", "pdf1 3=1250"),
            ("c.csv", "csv 3=1250 20=700"),
        ])),
        [
            group(&["a.pdf", "c.csv"], CSV_WITH_PDF),
            group(&["b.pdf", "c.csv"], CSV_WITH_PDF),
        ]
    );
}

#[test]
fn an_unclear_match_goes_to_review_even_with_one_csv_and_one_pdf() {
    assert_eq!(
        plans(&take_in(&[
            ("a.csv", "csv 3=1250 9=335 10=1 11=2"),
            ("a.pdf", "pdf 3=1250"),
        ])),
        [group(&["a.csv", "a.pdf"], Review(AmbiguousSources))]
    );
}

#[test]
fn exact_copies_are_set_aside_before_matching() {
    let intake = take_in(&[
        ("statement (1).pdf", "pdf 3=1250"),
        ("a.csv", "csv 3=1250"),
        ("statement.pdf", "pdf 3=1250"),
        ("backup/a.csv", "csv 3=1250"),
    ]);

    assert_eq!(
        plans(&intake),
        [group(&["a.csv", "statement (1).pdf"], CSV_WITH_PDF)]
    );
    let copy_of = |copy, original| DuplicateFile {
        file: file(copy),
        same_as: file(original),
    };
    assert_eq!(
        intake.duplicates,
        [
            copy_of("backup/a.csv", "a.csv"),
            copy_of("statement.pdf", "statement (1).pdf")
        ]
    );
}

#[test]
fn files_without_a_reader_go_to_review_alone() {
    assert_eq!(
        plans(&take_in(&[
            ("a.csv", "csv 3=1250"),
            ("b.xlsx", "xls"),
            ("c.csv", "a shopping list"),
        ])),
        [
            group(&["a.csv"], CSV_ALONE),
            group(&["b.xlsx"], Review(UnsupportedFormat)),
            group(&["c.csv"], Review(UnsupportedFormat)),
        ]
    );
}

#[test]
fn a_pdf_waits_while_an_unread_file_holds_most_of_its_amounts() {
    for unread in [
        "csv unclear 3=1250 9=335",
        "csv broken 3=1250 9=335 12=777",
        "a new layout 3=1250 9=335",
    ] {
        let intake = take_in(&[("a.csv", unread), ("b.pdf", "pdf 3=1250 9=335")]);

        assert_eq!(
            plans(&intake).last().unwrap(),
            &group(&["b.pdf"], Review(PossibleCsvNotRead)),
            "{unread}"
        );
    }
}

#[test]
fn an_unread_file_with_other_amounts_does_not_hold_back_a_pdf() {
    for unread in [
        "csv unclear 4=777",
        "csv broken 3=1250",
        "a shopping list",
        "xls",
        "locked",
        "outside",
    ] {
        let intake = take_in(&[("a.csv", unread), ("b.pdf", "pdf 3=1250 9=335")]);

        assert_eq!(
            plans(&intake).last().unwrap(),
            &group(&["b.pdf"], PdfOnly),
            "{unread}"
        );
    }
}

#[test]
fn a_pdf_without_readable_entries_waits_for_every_file_with_amounts() {
    let next_to = |unread| {
        let intake = take_in(&[("a.csv", unread), ("b.pdf", "pdf")]);
        plans(&intake).last().unwrap().1
    };

    assert_eq!(next_to("csv unclear 4=777"), Review(PossibleCsvNotRead));
    assert_eq!(next_to("a shopping list"), PdfOnly);
}

#[test]
fn a_csv_without_transactions_does_not_hold_back_a_pdf() {
    assert_eq!(
        plans(&take_in(&[("a.csv", "csv"), ("b.pdf", "pdf 3=1250")])),
        [group(&["a.csv"], CSV_ALONE), group(&["b.pdf"], PdfOnly)]
    );
}

#[test]
fn an_unread_file_does_not_hold_back_a_complete_pair() {
    assert_eq!(
        plans(&take_in(&[
            ("a.csv", "csv 3=1250"),
            ("a.pdf", "pdf 3=1250"),
            ("b.xlsx", "xls"),
        ])),
        [
            group(&["a.csv", "a.pdf"], CSV_WITH_PDF),
            group(&["b.xlsx"], Review(UnsupportedFormat)),
        ]
    );
}

#[test]
fn a_confirmed_fact_lets_a_csv_find_its_pdf() {
    let files = [("a.csv", "csv unclear 3=1250"), ("a.pdf", "pdf 3=1250")];
    assert_eq!(
        plans(&take_in(&files)),
        [
            group(&["a.csv"], Review(UnreadableSource)),
            group(&["a.pdf"], Review(PossibleCsvNotRead)),
        ]
    );

    let facts = ConfirmedFacts {
        currency: Some(Currency::Cad),
        ..ConfirmedFacts::default()
    };
    let for_another_file = BTreeMap::from([(fingerprint("csv other"), facts.clone())]);
    assert_eq!(
        plans(&take_in_confirmed(&files, &for_another_file)).len(),
        2
    );

    let for_this_file = BTreeMap::from([(fingerprint("csv unclear 3=1250"), facts)]);
    assert_eq!(
        plans(&take_in_confirmed(&files, &for_this_file)),
        [group(&["a.csv", "a.pdf"], CSV_WITH_PDF)]
    );
}

#[test]
fn a_refused_pdf_goes_to_review_and_never_counts_as_pdf_only() {
    assert_eq!(
        plans(&take_in(&[
            ("a.pdf", "pdf damaged"),
            ("b.pdf", "pdf 3=1250"),
        ])),
        [
            group(&["a.pdf"], Review(UnreadableSource)),
            group(&["b.pdf"], PdfOnly),
        ]
    );
}

#[test]
fn every_file_that_was_not_opened_is_reported_in_order() {
    let intake = take_in(&[
        ("c.csv", "outside"),
        ("b.csv", "locked"),
        ("a.csv", "outside"),
    ]);

    assert_eq!(plans(&intake), []);
    assert_eq!(
        intake.refused,
        [
            refused("a.csv", FileProblem::OutsideFolder),
            refused("b.csv", FileProblem::Unreadable),
            refused("c.csv", FileProblem::OutsideFolder),
        ]
    );
}

#[test]
fn a_group_carries_what_was_read() {
    let intake = take_in(&[("a.csv", "csv 3=1250"), ("a.pdf", "pdf 3=1250")]);
    let [csv, pdf] = &intake.groups[0].sources[..] else {
        panic!("expected a pair");
    };

    let statement = csv.content.statement().unwrap();
    let transaction = statement.rows[0].outcome.as_ref().unwrap();
    assert_eq!(transaction.posting_date(), Some(march(3)));
    assert_eq!(pdf.content.evidence().unwrap().entries.len(), 1);
    assert!(csv.content.evidence().is_none());
    assert!(pdf.content.statement().is_none());
    assert_eq!(csv.fingerprint, fingerprint("csv 3=1250"));
}

#[test]
fn debug_output_hides_file_names_and_content() {
    let files = [("card-1234.csv", "csv 3=1250"), ("copy.csv", "csv 3=1250")];
    let document = InMemoryFiles(&files).read(&file("copy.csv")).unwrap();
    let output = format!("{:?} {document:?}", take_in(&files));

    assert!(output.contains("StatementFile"));
    assert!(output.contains("Document"));
    for hidden in ["1234", "copy", "inbox", "1250", "SYNTHETIC"] {
        assert!(!output.contains(hidden), "{hidden}");
    }
}

#[test]
fn a_csv_that_does_not_say_its_direction_is_read_both_ways() {
    let text = "csv either way 3=1250 9=-335";
    let files = [("a.csv", text), ("a.pdf", "pdf 3=1250 9=-335")];
    let written = [(3, 1250), (9, -335)];

    let intake = take_in(&files);
    assert_eq!(plans(&intake), [group(&["a.csv", "a.pdf"], CSV_WITH_PDF)]);
    assert_eq!(
        intake.groups[0].sources[0].content,
        SourceContent::CsvInEitherDirection {
            purchases_positive: csv_writing(&written, SourceSign::PurchasesPositive),
            purchases_negative: csv_writing(&written, SourceSign::PurchasesNegative),
        }
    );

    let answer = ConfirmedFacts {
        source_sign: Some(SourceSign::PurchasesNegative),
        ..ConfirmedFacts::default()
    };
    let answered = take_in_confirmed(&files, &BTreeMap::from([(fingerprint(text), answer)]));
    assert_eq!(
        answered.groups[0].sources[0].content,
        SourceContent::Csv(Ok(csv_writing(&written, SourceSign::PurchasesNegative)))
    );
}

#[test]
fn a_csv_that_can_be_read_in_neither_direction_is_unreadable() {
    let intake = take_in(&[("a.csv", "csv either way damaged")]);

    assert_eq!(
        intake.groups[0].sources[0].content,
        SourceContent::Csv(Err(StatementProblem::UnrecognizedLayout))
    );
}

fn read_in_turn(visits: &[&[(&str, &str)]]) -> Vec<(usize, Vec<StatementGroup>)> {
    let reader = CountingReader::default();
    let readers = StatementReaders {
        detectors: &[&SyntheticReader],
        csv: &SyntheticReader,
        pdf: &reader,
        already_read: &EvidenceMemory::default(),
    };
    let visit = |files: &&[(&str, &str)]| {
        let intake = take_in_statements(&InMemoryFiles(files), &readers, &BTreeMap::new());
        (reader.readings.take(), intake.unwrap().groups)
    };
    visits.iter().map(visit).collect()
}

#[test]
fn a_pdf_is_read_once_while_it_stays_in_the_folder() {
    let march = ("march.pdf", "pdf1 3=1250");
    let damaged = ("damaged.pdf", "pdf damaged");
    let changed_march = ("march.pdf", "pdf1 3=1300");

    let visits = read_in_turn(&[
        &[march, damaged],
        &[damaged, march],
        &[changed_march, damaged],
        &[march],
    ]);

    let readings: Vec<usize> = visits.iter().map(|(readings, _)| *readings).collect();
    assert_eq!(readings, [2, 0, 1, 1]);
    assert_eq!(visits[1].1, visits[0].1);
    assert_ne!(visits[2].1, visits[0].1);
}

#[test]
fn a_pdf_that_took_too_long_is_tried_again() {
    let slow = [("slow.pdf", "pdf slow")];

    let visits = read_in_turn(&[&slow, &slow]);

    assert!(visits.iter().all(|(readings, _)| *readings == 1));
}
