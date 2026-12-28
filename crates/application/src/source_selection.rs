//! Chooses which document in a statement group supplies the transactions.

use syncengine_domain::{ExtractionPlan, ReviewReason, SourceFormat};

/// Select a transaction source for one already associated statement group.
///
/// The caller must establish workspace, account and period identity and remove
/// exact file duplicates first. Never pick an arbitrary winner among several CSV
/// sources. Unknown and XLSX documents require explicit review, even beside a
/// usable source, because no reader can account for their contents.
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
