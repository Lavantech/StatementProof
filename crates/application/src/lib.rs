//! Selects the primary transaction source for a group of related statement documents.

mod format_detector;
mod source_selection;
#[cfg(test)]
mod source_selection_tests;

pub use format_detector::FormatDetector;
pub use source_selection::plan_extraction;
