use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Serialize;
use statementproof_application::{
    ExportProblem, OutboxProblem, RecordedStatement, ReviewCause, ReviewItem, StatementExport,
    StatementReview,
};
use statementproof_local_processor::JobStatus;

use super::days::days;
use super::job_answers::{State, why_it_stopped};
use super::statement_gaps::{Gap, gaps_in};
use super::written_form::WrittenForm;
use crate::questions::Form;

#[derive(Serialize, JsonSchema)]
pub(crate) struct ExportList {
    workspace: String,
    state: State,
    stopped_by: Option<&'static str>,
    exports: Vec<ExportSummary>,
    waiting: Vec<Waiting>,
    files_not_opened: usize,
    files_not_pdf: usize,
    statement_gaps: Vec<Gap>,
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
struct ExportSummary {
    first_day: String,
    last_day: String,
    format: &'static str,
    transactions: usize,
    problem: Option<Problem>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Problem {
    DetailsForgotten,
    DoesNotFitTheFormat,
    FileFailedItsCheck,
    FileNameTaken,
    OutboxUnavailable,
    NotRecorded,
}

impl ExportList {
    pub(crate) fn new(
        workspace: String,
        unfinished: Option<&JobStatus>,
        exports: &[StatementExport],
        waiting: Vec<Waiting>,
        review: &StatementReview,
        recorded: &[RecordedStatement],
        questions: Vec<Form>,
    ) -> Self {
        Self {
            workspace,
            state: unfinished.map_or(State::Finished, |status| status.state.into()),
            stopped_by: unfinished.and_then(why_it_stopped),
            exports: exports.iter().map(ExportSummary::new).collect(),
            waiting,
            files_not_opened: review.refused.len(),
            files_not_pdf: review.other_files,
            statement_gaps: gaps_in(recorded),
            questions: questions.into_iter().map(WrittenForm::from).collect(),
        }
    }
}

impl Waiting {
    pub(crate) fn new(item: &ReviewItem, causes: &BTreeSet<ReviewCause>, question: Asked) -> Self {
        let (first_day, last_day) = printed_days(item).unzip();
        Self {
            causes: causes.iter().map(|cause| cause.code()).collect(),
            first_day,
            last_day,
            question,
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
            format: export.format.code(),
            transactions,
            problem,
        }
    }
}

impl From<ExportProblem> for Problem {
    fn from(problem: ExportProblem) -> Self {
        match problem {
            ExportProblem::DetailsForgotten => Self::DetailsForgotten,
            ExportProblem::DoesNotFitTheFormat => Self::DoesNotFitTheFormat,
            ExportProblem::FileUnreadable | ExportProblem::FileDiffers => Self::FileFailedItsCheck,
            ExportProblem::NotPublished(OutboxProblem::NameTaken) => Self::FileNameTaken,
            ExportProblem::NotPublished(OutboxProblem::Unwritable) => Self::OutboxUnavailable,
            ExportProblem::NotRecorded => Self::NotRecorded,
        }
    }
}

fn printed_days(item: &ReviewItem) -> Option<(String, String)> {
    let printed = item.pdf.evidence.as_ref().ok();
    let printed = printed.and_then(|evidence| evidence.period.found());
    let period = printed.or(item.next_decision.statement.period.as_ref())?;
    Some((period.first().to_string(), period.last().to_string()))
}
