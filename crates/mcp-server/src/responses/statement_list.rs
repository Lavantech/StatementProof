use schemars::JsonSchema;
use serde::Serialize;
use statementproof_application::{RecordedStatement, StatementIntake};

use super::days::days;
use super::statement_gaps::{Gap, gaps_in};

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct StatementList {
    files: FileCounts,
    recorded_statements: Vec<RecordedSummary>,
    statement_gaps: Vec<Gap>,
}

#[derive(Debug, Serialize, JsonSchema)]
struct FileCounts {
    pdf: usize,
    exact_copies: usize,
    not_opened: usize,
    not_pdf: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
struct RecordedSummary {
    first_day: String,
    last_day: String,
    transactions: Option<usize>,
    not_exported: Option<usize>,
}

impl StatementList {
    pub(crate) fn new(intake: &StatementIntake, recorded: &[RecordedStatement]) -> Self {
        Self {
            files: FileCounts {
                pdf: intake.statements.len(),
                exact_copies: intake.duplicates.len(),
                not_opened: intake.refused.len(),
                not_pdf: intake.other_files,
            },
            recorded_statements: recorded.iter().map(RecordedSummary::new).collect(),
            statement_gaps: gaps_in(recorded),
        }
    }
}

impl RecordedSummary {
    fn new(recorded: &RecordedStatement) -> Self {
        let (first_day, last_day) = days(&recorded.revision.key);
        let details = recorded.details.as_ref();
        Self {
            first_day,
            last_day,
            transactions: details.map(|statement| statement.contents().transactions.len()),
            not_exported: details.map(|_| recorded.never_exported().len()),
        }
    }
}
