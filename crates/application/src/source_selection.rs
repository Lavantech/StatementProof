use statementproof_domain::{ExtractionPlan, ReviewReason, SourceFormat};

#[must_use]
pub fn plan_extraction(sources: &[SourceFormat]) -> ExtractionPlan {
    use SourceFormat::{Csv, Pdf, Unknown, Xlsx};

    if sources
        .iter()
        .any(|source| matches!(source, Unknown | Xlsx))
    {
        return ExtractionPlan::Review(ReviewReason::UnsupportedFormat);
    }
    match sources {
        [] => ExtractionPlan::Review(ReviewReason::MissingSource),
        [Pdf] => ExtractionPlan::PdfOnly,
        [Csv] => ExtractionPlan::Csv {
            has_pdf_evidence: false,
        },
        [Csv, Pdf] | [Pdf, Csv] => ExtractionPlan::Csv {
            has_pdf_evidence: true,
        },
        _ => ExtractionPlan::Review(ReviewReason::AmbiguousSources),
    }
}
