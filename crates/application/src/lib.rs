mod entry_matching;
mod file_intake;
mod format_detector;
mod reconciliation;
mod source_selection;
mod statement_coverage;
mod statement_evidence;
mod statement_matching;
mod statement_parser;
mod statement_source;

pub use file_intake::{
    DuplicateFile, SourceContent, SourceFile, StatementGroup, StatementIntake, StatementReaders,
    take_in_statements,
};
pub use format_detector::FormatDetector;
pub use reconciliation::{Finding, Reconciliation, StatementFact, reconcile};
pub use source_selection::plan_extraction;
pub use statement_evidence::{
    Evidence, EvidenceProblem, EvidenceReader, PrintedDates, StatementEntry, StatementEvidence,
};
pub use statement_matching::{MatchCertainty, StatementMatch, match_statements};
pub use statement_parser::{
    ConfirmedFacts, DateOrder, MissingFact, ParsedRow, ParsedStatement, RowProblem,
    StatementParser, StatementProblem,
};
pub use statement_source::{
    Document, FileListing, FileProblem, RefusedFile, StatementFile, StatementSource, TooManyFiles,
};
