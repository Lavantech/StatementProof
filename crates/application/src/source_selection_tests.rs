use crate::plan_extraction;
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
        &[Xlsx, Unknown],
        &[Pdf, Pdf, Unknown],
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
        &[Xlsx, Xlsx],
        &[Csv, Xlsx],
        &[Pdf, Pdf],
        &[Csv, Pdf, Xlsx],
        &[Csv, Pdf, Pdf],
    ] {
        assert_eq!(
            plan_extraction(inputs),
            ExtractionPlan::Review(ReviewReason::AmbiguousSources)
        );
    }
}

#[test]
fn a_single_recognized_document_has_a_route() {
    assert_eq!(plan_extraction(&[Pdf]), ExtractionPlan::PdfOnly);

    for format in [Csv, Xlsx] {
        assert_eq!(
            plan_extraction(&[format]),
            ExtractionPlan::Structured {
                format,
                has_pdf_evidence: false
            }
        );
    }
}
