mod format_detector;
mod reconciliation;
mod source_selection;
mod statement_evidence;
mod statement_parser;

pub use format_detector::FormatDetector;
pub use reconciliation::{Finding, StatementFact, reconcile};
pub use source_selection::plan_extraction;
pub use statement_evidence::{
    Evidence, EvidenceProblem, EvidenceReader, PrintedDates, StatementEntry, StatementEvidence,
};
pub use statement_parser::{
    ConfirmedFacts, DateOrder, MissingFact, ParsedRow, ParsedStatement, RowProblem,
    StatementParser, StatementProblem,
};
