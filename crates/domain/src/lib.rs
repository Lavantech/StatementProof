//! Financial vocabulary and rules shared by SyncEngine's adapters.
//! This crate has no infrastructure dependencies.

/// Format recognized from document contents by a trusted, versioned reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFormat {
    /// A CSV statement with a recognized layout.
    Csv,
    /// An XLSX workbook with a recognized layout.
    Xlsx,
    /// A statement in PDF form.
    Pdf,
    /// An unsupported or ambiguous document.
    Unknown,
}

/// Possible next steps for one statement's primary transaction source.
/// A routing decision never authorizes an export or a network request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractionPlan {
    /// Read rows from a CSV or XLSX source and retain any matching PDF as evidence.
    Structured {
        /// The row-based format to read. Never [`SourceFormat::Pdf`] or
        /// [`SourceFormat::Unknown`].
        format: SourceFormat,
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
    /// At least one document has no trusted format mapping.
    UnsupportedFormat,
    /// More than one CSV or XLSX source, or more than one PDF, remains.
    AmbiguousSources,
}
