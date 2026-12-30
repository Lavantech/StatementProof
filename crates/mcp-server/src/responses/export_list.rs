use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::Serialize;
use statementproof_application::{
    ExportProblem, LeftOut, OutboxProblem, RecordedStatement, ReviewCause, ReviewItem,
    StatementExport,
};
use statementproof_domain::Date;
use statementproof_local_processor::JobStatus;

use super::days::{days, written};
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
    rows_left_out: Vec<RowsLeftOut>,
    files_not_opened: usize,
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
struct RowsLeftOut {
    rows: usize,
    first_day: Option<String>,
    last_day: Option<String>,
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
        left_out: &LeftOut,
        recorded: &[RecordedStatement],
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
            statement_gaps: gaps_in(recorded),
            questions: questions.into_iter().map(WrittenForm::from).collect(),
        }
    }
}

impl Waiting {
    pub(crate) fn new(item: &ReviewItem, causes: &BTreeSet<ReviewCause>, question: Asked) -> Self {
        let (first_day, last_day) = written(days_of(item));
        Self {
            causes: causes.iter().map(|cause| cause.code()).collect(),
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
