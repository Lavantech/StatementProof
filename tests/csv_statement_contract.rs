use syncengine_application::{ConfirmedFacts, FormatDetector, StatementParser, plan_extraction};
use syncengine_csv_statements::CsvStatementReader;
use syncengine_domain::{ExtractionPlan, ReviewReason, SourceFormat};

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
fn an_unknown_csv_layout_goes_to_review_even_beside_a_pdf() {
    let document = b"Posted,What,How much\n2026-03-02,SYNTHETIC GROCER,84.20\n";

    assert_eq!(
        plan_extraction(&[CsvStatementReader.detect(document), SourceFormat::Pdf]),
        ExtractionPlan::Review(ReviewReason::UnsupportedFormat)
    );
    assert!(
        CsvStatementReader
            .parse(document, &ConfirmedFacts::default())
            .is_err()
    );
}
