//! Checks which document in a statement group is chosen to supply the transactions.

use syncengine_application::plan_extraction;
use syncengine_domain::SourceFormat::{Csv, Pdf, Unknown, Xlsx};
use syncengine_domain::{ExtractionPlan, ReviewReason};

#[test]
fn missing_and_unknown_inputs_require_review() {
    assert_eq!(
        plan_extraction(&[]),
        ExtractionPlan::Review(ReviewReason::MissingSource)
    );

    for inputs in [
        &[Unknown][..],
        &[Pdf, Unknown],
        &[Unknown, Csv],
        &[Pdf, Pdf, Unknown],
    ] {
        assert_eq!(
            plan_extraction(inputs),
            ExtractionPlan::Review(ReviewReason::UnsupportedFormat)
        );
    }
}

#[test]
fn xlsx_requires_review_until_a_reader_exists() {
    for inputs in [
        &[Xlsx][..],
        &[Xlsx, Pdf],
        &[Pdf, Xlsx],
        &[Csv, Xlsx],
        &[Xlsx, Xlsx],
        &[Csv, Pdf, Xlsx],
        &[Xlsx, Unknown],
    ] {
        assert_eq!(
            plan_extraction(inputs),
            ExtractionPlan::Review(ReviewReason::UnsupportedFormat)
        );
    }
}

#[test]
fn conflicting_candidates_are_never_silently_dropped() {
    for inputs in [
        &[Csv, Csv][..],
        &[Pdf, Pdf],
        &[Csv, Pdf, Csv],
        &[Csv, Pdf, Pdf],
    ] {
        assert_eq!(
            plan_extraction(inputs),
            ExtractionPlan::Review(ReviewReason::AmbiguousSources)
        );
    }
}

#[test]
fn a_single_csv_or_pdf_has_a_route() {
    assert_eq!(plan_extraction(&[Pdf]), ExtractionPlan::PdfOnly);
    assert_eq!(
        plan_extraction(&[Csv]),
        ExtractionPlan::Csv {
            has_pdf_evidence: false
        }
    );
}
