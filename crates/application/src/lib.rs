//! Selects the primary transaction source for a group of related statement documents.

mod format_detector;
mod source_selection;

pub use format_detector::FormatDetector;
pub use source_selection::plan_extraction;
