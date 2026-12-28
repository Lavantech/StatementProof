//! Chooses which document in a statement group supplies the transactions.

use syncengine_domain::{ExtractionPlan, ReviewReason, SourceFormat};

/// Select a transaction source for one already associated statement group.
///
/// The caller must establish workspace, account and period identity and remove
/// exact file duplicates first. CSV and XLSX compete for the same role, so having
/// both is ambiguous. Never pick an arbitrary winner among them. Unknown
/// documents require explicit review.
#[must_use]
pub fn plan_extraction(sources: &[SourceFormat]) -> ExtractionPlan {
    use SourceFormat::{Csv, Pdf, Unknown, Xlsx};

    if sources.contains(&Unknown) {
        return ExtractionPlan::Review(ReviewReason::UnsupportedFormat);
    }
    match sources {
        [] => ExtractionPlan::Review(ReviewReason::MissingSource),
        [Pdf] => ExtractionPlan::PdfOnly,
        [format @ (Csv | Xlsx)] => ExtractionPlan::Structured {
            format: *format,
            has_pdf_evidence: false,
        },
        [format @ (Csv | Xlsx), Pdf] | [Pdf, format @ (Csv | Xlsx)] => ExtractionPlan::Structured {
            format: *format,
            has_pdf_evidence: true,
        },
        _ => ExtractionPlan::Review(ReviewReason::AmbiguousSources),
    }
}
