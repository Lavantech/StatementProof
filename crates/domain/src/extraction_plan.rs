#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractionPlan {
    Csv { has_pdf_evidence: bool },
    PdfOnly,
    Review(ReviewReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewReason {
    MissingSource,
    UnsupportedFormat,
    AmbiguousSources,
    UnreadableSource,
    PossibleCsvNotRead,
}
