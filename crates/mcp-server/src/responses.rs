use schemars::JsonSchema;
use serde::Serialize;
use statementproof_application::{
    ExportProblem, ItemOutcome, LeftOut, OutboxProblem, RecordedStatement, StatementExport,
    StatementIntake, StatementKey,
};
use statementproof_domain::ExtractionPlan;
use statementproof_local_processor::{JobState, JobStatus, StartedJob};

use crate::tool_problem::ToolProblem;

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct StatementList {
    workspaces: Vec<WorkspaceStatements>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct WorkspaceStatements {
    workspace: String,
    files: FileCounts,
    recorded_statements: Vec<RecordedSummary>,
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

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Started {
    workspace: String,
    job_id: String,
    total: usize,
    is_continued: bool,
    leaves_out_new_files: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Status {
    workspace: String,
    job_id: String,
    state: State,
    total: usize,
    finished: usize,
    recorded: usize,
    unchanged: usize,
    corrected: usize,
    needs_review: usize,
    stopped_by: Option<&'static str>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum State {
    Running,
    Interrupted,
    Finished,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct ReviewList {
    workspace: String,
    job_id: String,
    items: Vec<ReviewItem>,
    rows_left_out: usize,
    files_not_opened: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
struct ReviewItem {
    item: usize,
    causes: Vec<&'static str>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct ExportList {
    workspace: String,
    exports: Vec<ExportSummary>,
}

#[derive(Debug, Serialize, JsonSchema)]
struct ExportSummary {
    first_day: String,
    last_day: String,
    transactions: usize,
    problem: Option<Problem>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Problem {
    DetailsForgotten,
    FileFailedItsCheck,
    FileNameTaken,
    OutboxUnavailable,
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

impl Started {
    pub(crate) fn new(workspace: String, started: &StartedJob) -> Self {
        Self {
            workspace,
            job_id: started.id.to_string(),
            total: started.total,
            is_continued: started.is_continued,
            leaves_out_new_files: started.leaves_out_new_files,
        }
    }
}

impl Status {
    pub(crate) fn new(workspace: String, status: &JobStatus) -> Self {
        let outcomes: Vec<&ItemOutcome> = status
            .job
            .items
            .iter()
            .filter_map(|item| item.outcome.as_ref())
            .collect();
        let count = |is_counted: fn(&ItemOutcome) -> bool| {
            outcomes
                .iter()
                .filter(|outcome| is_counted(outcome))
                .count()
        };
        Self {
            workspace,
            job_id: status.job.id.to_string(),
            state: match status.state {
                JobState::Running => State::Running,
                JobState::Interrupted => State::Interrupted,
                JobState::Finished => State::Finished,
            },
            total: status.job.items.len(),
            finished: outcomes.len(),
            recorded: count(|outcome| matches!(outcome, ItemOutcome::Recorded(_))),
            unchanged: count(|outcome| matches!(outcome, ItemOutcome::Unchanged(_))),
            corrected: count(|outcome| matches!(outcome, ItemOutcome::Corrected(_))),
            needs_review: count(|outcome| matches!(outcome, ItemOutcome::NeedsReview(_))),
            stopped_by: status
                .stopped_by
                .map(|failure| ToolProblem::from(failure).into()),
        }
    }
}

impl ReviewList {
    pub(crate) fn new(workspace: String, status: &JobStatus, left_out: &LeftOut) -> Self {
        let items =
            (1..)
                .zip(&status.job.items)
                .filter_map(|(item, job_item)| match &job_item.outcome {
                    Some(ItemOutcome::NeedsReview(causes)) => Some(ReviewItem {
                        item,
                        causes: causes.iter().map(|cause| cause.code()).collect(),
                    }),
                    _ => None,
                });
        Self {
            workspace,
            job_id: status.job.id.to_string(),
            items: items.collect(),
            rows_left_out: left_out.rows.iter().map(|rows| rows.count).sum(),
            files_not_opened: left_out.refused.len(),
        }
    }
}

impl ExportList {
    pub(crate) fn new(workspace: String, exports: &[StatementExport]) -> Self {
        Self {
            workspace,
            exports: exports.iter().map(ExportSummary::new).collect(),
        }
    }
}

impl ExportSummary {
    fn new(export: &StatementExport) -> Self {
        let (first_day, last_day) = days(&export.key);
        let (transactions, problem) = match &export.result {
            Ok(exported) => (exported.transactions, None),
            Err(problem) => (0, Some((*problem).into())),
        };
        Self {
            first_day,
            last_day,
            transactions,
            problem,
        }
    }
}

impl From<ExportProblem> for Problem {
    fn from(problem: ExportProblem) -> Self {
        match problem {
            ExportProblem::DetailsForgotten => Self::DetailsForgotten,
            ExportProblem::FileUnreadable | ExportProblem::FileDiffers => Self::FileFailedItsCheck,
            ExportProblem::NotPublished(OutboxProblem::NameTaken) => Self::FileNameTaken,
            ExportProblem::NotPublished(OutboxProblem::Unwritable) => Self::OutboxUnavailable,
        }
    }
}

fn days(key: &StatementKey) -> (String, String) {
    (
        key.period.first().to_string(),
        key.period.last().to_string(),
    )
}
