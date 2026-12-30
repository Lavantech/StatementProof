use schemars::JsonSchema;
use serde::Serialize;
use statementproof_application::{RecordedStatement, StatementIntake};
use statementproof_domain::ExtractionPlan;

use super::days::days;
use super::statement_gaps::{Gap, gaps_in};

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct StatementList {
    workspaces: Vec<WorkspaceStatements>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct WorkspaceStatements {
    workspace: String,
    files: FileCounts,
    recorded_statements: Vec<RecordedSummary>,
    statement_gaps: Vec<Gap>,
}

#[derive(Debug, Default, Serialize, JsonSchema)]
struct FileCounts {
    csv_with_pdf: usize,
    csv_without_pdf: usize,
    pdf_without_csv: usize,
    needs_review: usize,
    exact_copies: usize,
    refused: usize,
    other: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
struct RecordedSummary {
    first_day: String,
    last_day: String,
    transactions: Option<usize>,
    not_exported: Option<usize>,
}

impl StatementList {
    pub(crate) fn new(workspaces: Vec<WorkspaceStatements>) -> Self {
        Self { workspaces }
    }
}

impl WorkspaceStatements {
    pub(crate) fn new(
        workspace: String,
        intake: &StatementIntake,
        recorded: &[RecordedStatement],
    ) -> Self {
        let mut files = FileCounts {
            exact_copies: intake.duplicates.len(),
            refused: intake.refused.len(),
            other: intake.other_files,
            ..FileCounts::default()
        };
        for group in &intake.groups {
            let count = match group.plan {
                ExtractionPlan::Csv {
                    has_pdf_evidence: true,
                } => &mut files.csv_with_pdf,
                ExtractionPlan::Csv {
                    has_pdf_evidence: false,
                } => &mut files.csv_without_pdf,
                ExtractionPlan::PdfOnly => &mut files.pdf_without_csv,
                ExtractionPlan::Review(_) => &mut files.needs_review,
            };
            *count = count.saturating_add(1);
        }
        Self {
            workspace,
            files,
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
            transactions: details.map(|details| details.statement.contents().transactions.len()),
            not_exported: details.map(|details| details.not_exported.len()),
        }
    }
}
