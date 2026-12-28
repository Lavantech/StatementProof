//! Financial vocabulary and rules shared by SyncEngine's adapters.
//! This crate has no infrastructure dependencies.

mod extraction_plan;
mod source_format;

pub use extraction_plan::{ExtractionPlan, ReviewReason};
pub use source_format::SourceFormat;
