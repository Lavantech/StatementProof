use statementproof_application::{
    ConfirmedFacts, FormatDetector, StatementParser, StatementProblem, plan_extraction,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::{ExtractionPlan, ReviewReason, SourceFormat};

#[test]
fn a_recognized_csv_beside_a_pdf_is_planned_and_read() {
    let document = b"Date,Description,Debit (CAD),Credit (CAD)\n\
        2026-03-02,SYNTHETIC GROCER,84.20,\n";

    assert_eq!(
        plan_extraction(&[CsvStatementReader.detect(document), SourceFormat::Pdf]),
        ExtractionPlan::Csv {
            has_pdf_evidence: true
        }
    );
    let statement = CsvStatementReader
        .parse(document, &ConfirmedFacts::default())
        .unwrap();
    assert_eq!(statement.rows.len(), 1);
}

#[test]
fn a_csv_with_unknown_columns_is_planned_and_waits_for_their_match() {
    let document = b"Posted,What,How much\n2026-03-02,SYNTHETIC GROCER,84.20\n";

    assert_eq!(
        plan_extraction(&[CsvStatementReader.detect(document), SourceFormat::Pdf]),
        ExtractionPlan::Csv {
            has_pdf_evidence: true
        }
    );
    assert!(matches!(
        CsvStatementReader.parse(document, &ConfirmedFacts::default()),
        Err(StatementProblem::UnknownColumns(_))
    ));
}

#[test]
fn a_file_without_rows_or_known_columns_goes_to_review_even_beside_a_pdf() {
    let document = b"Posted,What,How much\nSYNTHETIC GROCER,84.20\n";

    assert_eq!(
        plan_extraction(&[CsvStatementReader.detect(document), SourceFormat::Pdf]),
        ExtractionPlan::Review(ReviewReason::UnsupportedFormat)
    );
    assert_eq!(
        CsvStatementReader.parse(document, &ConfirmedFacts::default()),
        Err(StatementProblem::UnrecognizedLayout)
    );
}
