//! Recognizes the format of a statement document from its contents.

use syncengine_domain::SourceFormat;

/// A bank adapter recognizes supported documents using their contents.
/// Unrecognized layouts must yield [`SourceFormat::Unknown`].
pub trait FormatDetector {
    /// Inspect a local document without performing I/O or model inference.
    fn detect(&self, document: &[u8]) -> SourceFormat;
}
