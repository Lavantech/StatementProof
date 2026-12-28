//! Formats a statement document can be recognized as.

/// Format recognized from document contents by a trusted, versioned reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceFormat {
    /// A CSV statement with a recognized layout.
    Csv,
    /// An XLSX workbook. No reader exists yet, so it goes to review.
    Xlsx,
    /// A statement in PDF form.
    Pdf,
    /// An unsupported or ambiguous document.
    Unknown,
}
