use schemars::JsonSchema;
use serde::Serialize;
use statementproof_application::{ItemOutcome, LeftOut};
use statementproof_local_processor::{JobState, JobStatus, StartedJob};

use crate::tool_problem::ToolProblem;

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
pub(super) enum State {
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

impl From<JobState> for State {
    fn from(state: JobState) -> Self {
        match state {
            JobState::Running => Self::Running,
            JobState::Interrupted => Self::Interrupted,
            JobState::Finished => Self::Finished,
        }
    }
}

pub(super) fn why_it_stopped(status: &JobStatus) -> Option<&'static str> {
    status
        .stopped_by
        .map(|failure| ToolProblem::from(failure).into())
}
