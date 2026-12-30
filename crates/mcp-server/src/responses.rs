use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use statementproof_application::{
    ExportProblem, ItemOutcome, LeftOut, OutboxProblem, RecordedStatement, ReviewItem,
    StatementExport, StatementIntake, StatementKey,
};
use statementproof_domain::{Date, ExtractionPlan};
use statementproof_local_processor::{JobState, JobStatus, StartedJob};

use crate::questions::{Choice, Form, Kind, Question, open_causes};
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
    items: Vec<JobItem>,
    rows_left_out: usize,
    files_not_opened: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
struct JobItem {
    item: usize,
    causes: Vec<&'static str>,
}

#[derive(Serialize, JsonSchema)]
pub(crate) struct ExportList {
    workspace: String,
    state: State,
    stopped_by: Option<&'static str>,
    exports: Vec<ExportSummary>,
    waiting: Vec<Waiting>,
    rows_left_out: Vec<RowsLeftOut>,
    files_not_opened: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    questions: Vec<WrittenForm>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct Waiting {
    causes: Vec<&'static str>,
    first_day: Option<String>,
    last_day: Option<String>,
    question: Asked,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Asked {
    None,
    NotAnswered,
    NotPossible,
    Open,
}

#[derive(Debug, Serialize, JsonSchema)]
struct RowsLeftOut {
    rows: usize,
    first_day: Option<String>,
    last_day: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct WrittenForm {
    question_id: String,
    about: String,
    ask_for: Vec<WrittenQuestion>,
}

#[derive(Serialize, JsonSchema)]
struct WrittenQuestion {
    name: String,
    label: String,
    hint: String,
    choices: BTreeMap<String, String>,
    suggested: String,
    is_required: bool,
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
            state: status.state.into(),
            total: status.job.items.len(),
            finished: outcomes.len(),
            recorded: count(|outcome| matches!(outcome, ItemOutcome::Recorded(_))),
            unchanged: count(|outcome| matches!(outcome, ItemOutcome::Unchanged(_))),
            corrected: count(|outcome| matches!(outcome, ItemOutcome::Corrected(_))),
            needs_review: count(|outcome| matches!(outcome, ItemOutcome::NeedsReview(_))),
            stopped_by: why_it_stopped(status),
        }
    }
}

impl ReviewList {
    pub(crate) fn new(workspace: String, status: &JobStatus, left_out: &LeftOut) -> Self {
        let items =
            (1..)
                .zip(&status.job.items)
                .filter_map(|(item, job_item)| match &job_item.outcome {
                    Some(ItemOutcome::NeedsReview(causes)) => Some(JobItem {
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
    pub(crate) fn new(
        workspace: String,
        unfinished: Option<&JobStatus>,
        exports: &[StatementExport],
        waiting: Vec<Waiting>,
        left_out: &LeftOut,
        questions: Vec<Form>,
    ) -> Self {
        Self {
            workspace,
            state: unfinished.map_or(State::Finished, |status| status.state.into()),
            stopped_by: unfinished.and_then(why_it_stopped),
            exports: exports.iter().map(ExportSummary::new).collect(),
            waiting,
            rows_left_out: left_out.rows.iter().map(RowsLeftOut::new).collect(),
            files_not_opened: left_out.refused.len(),
            questions: questions.into_iter().map(WrittenForm::from).collect(),
        }
    }
}

impl Waiting {
    pub(crate) fn new(item: &ReviewItem, question: Asked) -> Self {
        let (first_day, last_day) = written(days_of(item));
        Self {
            causes: open_causes(item)
                .into_iter()
                .map(|cause| cause.code())
                .collect(),
            first_day,
            last_day,
            question,
        }
    }
}

impl RowsLeftOut {
    fn new(rows: &statementproof_application::RowsLeftOut) -> Self {
        let (first_day, last_day) = written(rows.days);
        Self {
            rows: rows.count,
            first_day,
            last_day,
        }
    }
}

impl From<Form> for WrittenForm {
    fn from(form: Form) -> Self {
        Self {
            question_id: form.id,
            about: form.message,
            ask_for: form
                .questions
                .into_iter()
                .map(WrittenQuestion::from)
                .collect(),
        }
    }
}

impl From<Question> for WrittenQuestion {
    fn from(question: Question) -> Self {
        let choices = match question.kind {
            Kind::Choice(choices) => choices,
            Kind::Yes => vec![Choice {
                value: true.to_string(),
                meaning: question.label.clone(),
            }],
            Kind::Digits | Kind::Day | Kind::Text => Vec::new(),
        };
        Self {
            name: question.name,
            label: question.label,
            hint: question.hint,
            choices: choices
                .into_iter()
                .map(|choice| (choice.value, choice.meaning))
                .collect(),
            suggested: question.suggested,
            is_required: question.is_required,
        }
    }
}

impl From<JobState> for State {
    fn from(state: JobState) -> Self {
        match state {
            JobState::Running => Self::Running,
            JobState::Interrupted => Self::Interrupted,
            JobState::Finished => Self::Finished,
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

fn why_it_stopped(status: &JobStatus) -> Option<&'static str> {
    status
        .stopped_by
        .map(|failure| ToolProblem::from(failure).into())
}

fn days_of(item: &ReviewItem) -> Option<(Date, Date)> {
    let sources = &item.group.sources;
    let printed = sources
        .iter()
        .filter_map(|source| source.content.evidence())
        .find_map(|evidence| evidence.period.found());
    let period = printed.or(item.next_decision.statement.period.as_ref());
    if let Some(period) = period {
        return Some((period.first(), period.last()));
    }
    let days = sources
        .iter()
        .filter_map(|source| source.content.statement())
        .flat_map(|statement| &statement.rows)
        .filter_map(|row| row.outcome.as_ref().ok())
        .filter_map(|transaction| {
            transaction
                .posting_date()
                .or(transaction.transaction_date())
        });
    let days: BTreeSet<Date> = days.collect();
    days.first().copied().zip(days.last().copied())
}

fn written(days: Option<(Date, Date)>) -> (Option<String>, Option<String>) {
    let (first, last) = days.unzip();
    (
        first.map(|day| day.to_string()),
        last.map(|day| day.to_string()),
    )
}

fn days(key: &StatementKey) -> (String, String) {
    (
        key.period.first().to_string(),
        key.period.last().to_string(),
    )
}
