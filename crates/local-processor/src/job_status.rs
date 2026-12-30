use statementproof_application::{Job, JobId, JobProblem, StatementIntake, StoreProblem};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedJob {
    pub id: JobId,
    pub total: usize,
    pub is_continued: bool,
    pub leaves_out_new_files: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobStatus {
    pub job: Job,
    pub state: JobState,
    pub stopped_by: Option<JobFailure>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Running,
    Interrupted,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobFailure {
    Store(StoreProblem),
    Internal,
}

impl StartedJob {
    pub(crate) fn continued(job: &Job, intake: &StatementIntake) -> Self {
        Self {
            id: job.id.clone(),
            total: job.items.len(),
            is_continued: true,
            leaves_out_new_files: !job.covers(intake),
        }
    }
}

impl From<JobProblem> for JobFailure {
    fn from(problem: JobProblem) -> Self {
        match problem {
            JobProblem::Store(problem) => Self::Store(problem),
            JobProblem::UnknownJob => Self::Internal,
        }
    }
}
