//! Next steps for a statement group, and the reasons one needs review.

/// Possible next steps for one statement's primary transaction source.
/// A routing decision never authorizes an export or a network request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractionPlan {
    /// Read rows from the CSV source and retain any matching PDF as evidence.
    Csv {
        /// Whether a complementary PDF is available.
        has_pdf_evidence: bool,
    },
    /// Only a PDF is available. A separate privacy decision governs AI use.
    PdfOnly,
    /// No safe choice of primary source exists.
    Review(ReviewReason),
}

/// Why a statement requires human attention before extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewReason {
    /// No source documents were supplied.
    MissingSource,
    /// At least one document is unrecognized or has no reader yet, such as XLSX.
    UnsupportedFormat,
    /// More than one CSV source, or more than one PDF, remains.
    AmbiguousSources,
}
