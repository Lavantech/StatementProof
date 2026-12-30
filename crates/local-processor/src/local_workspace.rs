use std::collections::BTreeMap;
use std::io::{self, Write};
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use statementproof_application::{
    ConfirmedFacts, DecisionProblem, DecisionStore, ExportScope, ExportTools, Job, JobId,
    JobProblem, JobStore, LeftOut, OwnerDecision, RecordedStatement, SourceSet, StatementExport,
    StatementHistory, StatementIntake, StatementReaders, StatementReview, StoreProblem,
    TooManyFiles, decide, discard_wrong_reading, export_statements, left_out, review_statements,
    run_job, start_job, take_back_csv_answers, take_in_statements,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::Fingerprint;
use statementproof_ofx_export::{OfxReader, OfxWriter};
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_statement_files::Workspace;

use crate::WorkspacePolicy;
use crate::shared_store::SharedStore;
use crate::workspace_ai::WorkspaceAi;

const PAUSE: Duration = Duration::from_millis(20);

#[derive(Debug)]
pub struct LocalWorkspace {
    folders: Workspace,
    store: SharedStore,
    policy: WorkspacePolicy,
    ai: WorkspaceAi,
    background: Mutex<Option<BackgroundJob>>,
}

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
pub enum JobFailure {
    Store(StoreProblem),
    Internal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Running,
    Interrupted,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingProblem {
    TooManyFiles,
    Store(StoreProblem),
}

#[derive(Debug)]
struct BackgroundJob {
    id: JobId,
    thread: JoinHandle<()>,
    failure: Arc<OnceLock<JobFailure>>,
    was_awaited: bool,
}

impl LocalWorkspace {
    pub(crate) fn new(
        folders: Workspace,
        store: SharedStore,
        policy: WorkspacePolicy,
        ai: WorkspaceAi,
    ) -> Self {
        Self {
            folders,
            store,
            policy,
            ai,
            background: Mutex::default(),
        }
    }

    pub fn take_in(&self) -> Result<StatementIntake, ProcessingProblem> {
        let decisions = self.store.decisions().map_err(ProcessingProblem::Store)?;
        self.read_files(&decisions.csv_facts())
            .map_err(|TooManyFiles| ProcessingProblem::TooManyFiles)
    }

    pub fn left_out(&self) -> Result<LeftOut, ProcessingProblem> {
        let decisions = self.store.decisions().map_err(ProcessingProblem::Store)?;
        let intake = self
            .read_files(&decisions.csv_facts())
            .map_err(|TooManyFiles| ProcessingProblem::TooManyFiles)?;
        Ok(left_out(&intake, &decisions))
    }

    pub fn review(&self) -> Result<StatementReview, ProcessingProblem> {
        review_statements(
            self.take_in()?,
            &self.ai.rules(self.policy.missing_posting_dates),
            &self.store,
        )
        .map_err(ProcessingProblem::Store)
    }

    pub fn decide(&self, decision: &OwnerDecision) -> Result<(), DecisionProblem> {
        decide(
            decision,
            |csv_facts| self.read_files(csv_facts),
            &self.ai.rules(self.policy.missing_posting_dates),
            &mut self.store.clone(),
        )
    }

    pub fn take_back_csv_answers(&self, sources: &SourceSet) -> Result<(), ProcessingProblem> {
        take_back_csv_answers(
            sources,
            &self.take_in()?,
            &self.ai.rules(self.policy.missing_posting_dates),
            &mut self.store.clone(),
        )
        .map_err(ProcessingProblem::Store)
    }

    pub fn statements(&self) -> Result<Vec<RecordedStatement>, ProcessingProblem> {
        self.store.statements().map_err(ProcessingProblem::Store)
    }

    pub fn process(&self) -> Result<StartedJob, ProcessingProblem> {
        let mut background = self.background();
        let latest = self.store.latest_job().map_err(ProcessingProblem::Store)?;
        let unfinished = latest.filter(|job| !is_finished(job));
        let running = background.as_ref().and_then(BackgroundJob::running);
        let is_running = unfinished
            .as_ref()
            .is_some_and(|job| running == Some(&job.id));
        let intake = self.take_in()?;
        let started = match unfinished {
            Some(job) if is_running => return Ok(StartedJob::continued(&job, &intake)),
            Some(job) if job.covers(&intake) => StartedJob::continued(&job, &intake),
            _ => self.start(&intake)?,
        };
        *background = Some(self.run_in_background(started.id.clone(), intake));
        Ok(started)
    }

    pub fn process_within(&self, limit: Duration) -> Result<JobStatus, ProcessingProblem> {
        let started = self.process()?;
        self.await_job(&started.id, limit)
    }

    pub fn resume_within(&self, limit: Duration) -> Result<JobStatus, ProcessingProblem> {
        match self.job_nobody_awaited()? {
            Some(id) => self.await_job(&id, limit),
            None => self.process_within(limit),
        }
    }

    #[must_use]
    pub fn uses_ai(&self) -> bool {
        self.ai.is_chosen()
    }

    pub fn read_again(&self, sources: &SourceSet) -> Result<StartedJob, ProcessingProblem> {
        if self.running_job().is_none() {
            discard_wrong_reading(
                sources,
                &self.take_in()?,
                &self.ai.rules(self.policy.missing_posting_dates),
                &mut self.store.clone(),
            )
            .map_err(ProcessingProblem::Store)?;
        }
        self.process()
    }

    pub fn job(&self, id: Option<&JobId>) -> Result<Option<JobStatus>, ProcessingProblem> {
        let running = self.running_job();
        let job = match id {
            Some(id) => self.stored_job(id)?,
            None => self.store.latest_job().map_err(ProcessingProblem::Store)?,
        };
        Ok(job.map(|job| {
            let (state, stopped_by) = if is_finished(&job) {
                (JobState::Finished, None)
            } else if running.as_ref() == Some(&job.id) {
                (JobState::Running, None)
            } else {
                (JobState::Interrupted, self.failure_of(&job.id))
            };
            JobStatus {
                job,
                state,
                stopped_by,
            }
        }))
    }

    pub fn export(&self, scope: ExportScope) -> Result<Vec<StatementExport>, ProcessingProblem> {
        let tools = ExportTools {
            writer: &OfxWriter,
            reader: &OfxReader,
            outbox: self.folders.outbox(),
        };
        export_statements(scope, &mut self.store.clone(), &tools).map_err(ProcessingProblem::Store)
    }

    fn read_files(
        &self,
        csv_facts: &BTreeMap<Fingerprint, ConfirmedFacts>,
    ) -> Result<StatementIntake, TooManyFiles> {
        let readers = StatementReaders {
            detectors: &[&CsvStatementReader, &PdfStatementReader],
            csv: &CsvStatementReader,
            pdf: &PdfStatementReader,
        };
        take_in_statements(self.folders.statements(), &readers, csv_facts)
    }

    fn stored_job(&self, id: &JobId) -> Result<Option<Job>, ProcessingProblem> {
        self.store.job(id).map_err(ProcessingProblem::Store)
    }

    fn start(&self, intake: &StatementIntake) -> Result<StartedJob, ProcessingProblem> {
        let id = start_job(intake, &mut self.store.clone()).map_err(ProcessingProblem::Store)?;
        Ok(StartedJob {
            id,
            total: intake.groups.len(),
            is_continued: false,
            leaves_out_new_files: false,
        })
    }

    fn run_in_background(&self, id: JobId, intake: StatementIntake) -> BackgroundJob {
        let mut store = self.store.clone();
        let missing_posting_dates = self.policy.missing_posting_dates;
        let ai = self.ai.clone();
        let job = id.clone();
        let failure = Arc::new(OnceLock::new());
        let reported = Arc::clone(&failure);
        let thread = thread::spawn(move || {
            let result = run_job(
                &job,
                &intake,
                &ai.rules(missing_posting_dates),
                &mut store,
                &mut |_| ControlFlow::Continue(()),
            );
            if let Err(problem) = result {
                reported.get_or_init(|| JobFailure::from(problem));
                drop(writeln!(
                    io::stderr(),
                    "statementproof: a job stopped: {problem:?}"
                ));
            }
        });
        BackgroundJob {
            id,
            thread,
            failure,
            was_awaited: false,
        }
    }

    fn await_job(&self, id: &JobId, limit: Duration) -> Result<JobStatus, ProcessingProblem> {
        let started = Instant::now();
        while self.running_job().as_ref() == Some(id)
            && let Some(left) = limit.checked_sub(started.elapsed())
        {
            thread::sleep(left.min(PAUSE));
        }
        let status = self
            .job(Some(id))?
            .ok_or(ProcessingProblem::Store(StoreProblem::Damaged))?;
        let mut background = self.background();
        if let Some(job) = background.as_mut().filter(|job| job.id == *id) {
            job.was_awaited = status.state != JobState::Running;
        }
        Ok(status)
    }

    fn job_nobody_awaited(&self) -> Result<Option<JobId>, ProcessingProblem> {
        let background = self.background();
        let id = background
            .as_ref()
            .filter(|job| !job.was_awaited)
            .map(|job| job.id.clone());
        drop(background);
        let Some(id) = id else {
            return Ok(None);
        };
        let intake = self.take_in()?;
        let status = self.job(Some(&id))?;
        Ok(status
            .filter(|status| status.state != JobState::Interrupted && status.job.covers(&intake))
            .map(|_| id))
    }

    fn running_job(&self) -> Option<JobId> {
        let background = self.background();
        background
            .as_ref()
            .and_then(BackgroundJob::running)
            .cloned()
    }

    fn failure_of(&self, id: &JobId) -> Option<JobFailure> {
        let background = self.background();
        let stopped = background.as_ref().filter(|job| job.id == *id)?;
        Some(stopped.failure())
    }

    fn background(&self) -> MutexGuard<'_, Option<BackgroundJob>> {
        self.background
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl StartedJob {
    fn continued(job: &Job, intake: &StatementIntake) -> Self {
        Self {
            id: job.id.clone(),
            total: job.items.len(),
            is_continued: true,
            leaves_out_new_files: !job.covers(intake),
        }
    }
}

impl BackgroundJob {
    fn running(&self) -> Option<&JobId> {
        (!self.thread.is_finished()).then_some(&self.id)
    }

    fn failure(&self) -> JobFailure {
        self.failure.get().copied().unwrap_or(JobFailure::Internal)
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

fn is_finished(job: &Job) -> bool {
    job.items.iter().all(|item| item.outcome.is_some())
}
