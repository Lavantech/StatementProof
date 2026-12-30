use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use statementproof_application::{
    AssessmentRules, ConfirmedFacts, DecisionProblem, DecisionStore, EvidenceMemory, ExportFormat,
    ExportScope, Job, JobId, JobStore, LeftOut, OwnerDecision, RecordedStatement, SourceSet,
    StatementExport, StatementHistory, StatementIntake, StatementReaders, StatementReview,
    StoreProblem, TooManyFiles, decide, discard_wrong_reading, export_statements, left_out,
    review_statements, run_job, start_job, take_back_csv_answers, take_in_statements,
};
use statementproof_csv_statements::CsvStatementReader;
use statementproof_domain::Fingerprint;
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_statement_files::Workspace;

use crate::background_job::BackgroundJob;
use crate::export_tools::tools_for;
use crate::shared_store::SharedStore;
use crate::workspace_ai::WorkspaceAi;
use crate::{JobFailure, JobState, JobStatus, StartedJob, WorkspacePolicy};

const PAUSE: Duration = Duration::from_millis(20);
const MOST_OTHER_READINGS: usize = 3;

#[derive(Debug)]
pub struct LocalWorkspace {
    folders: Workspace,
    store: SharedStore,
    policy: WorkspacePolicy,
    ai: WorkspaceAi,
    already_read: EvidenceMemory,
    background: Mutex<Option<BackgroundJob>>,
    other_readings: Mutex<BTreeMap<SourceSet, usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnotherReading {
    Started(StartedJob),
    StillBusy,
    TooMany,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingProblem {
    TooManyFiles,
    Store(StoreProblem),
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
            already_read: EvidenceMemory::default(),
            background: Mutex::default(),
            other_readings: Mutex::default(),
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
        review_statements(self.take_in()?, &self.rules(), &self.store)
            .map_err(ProcessingProblem::Store)
    }

    pub fn decide(&self, decision: &OwnerDecision) -> Result<(), DecisionProblem> {
        decide(
            decision,
            |csv_facts| self.read_files(csv_facts),
            &self.rules(),
            &mut self.store.clone(),
        )
    }

    pub fn take_back_csv_answers(&self, sources: &SourceSet) -> Result<(), ProcessingProblem> {
        take_back_csv_answers(
            sources,
            &self.take_in()?,
            &self.rules(),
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
        *background = Some(self.run(started.id.clone(), intake));
        Ok(started)
    }

    pub fn process_within(&self, limit: Duration) -> Result<JobStatus, ProcessingProblem> {
        let called = Instant::now();
        if let Some(busy) = self.still_running_after(limit)? {
            return Ok(busy);
        }
        let started = self.process()?;
        self.await_job(&started.id, limit.saturating_sub(called.elapsed()))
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

    pub fn read_again(
        &self,
        sources: &SourceSet,
        limit: Duration,
    ) -> Result<AnotherReading, ProcessingProblem> {
        if self.still_running_after(limit)?.is_some() {
            return Ok(AnotherReading::StillBusy);
        }
        if !self.allow_another_reading(sources)? {
            return Ok(AnotherReading::TooMany);
        }
        self.process().map(AnotherReading::Started)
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

    pub fn export(
        &self,
        scope: ExportScope,
        asked_for: &BTreeSet<ExportFormat>,
    ) -> Result<Vec<StatementExport>, ProcessingProblem> {
        let formats = if asked_for.is_empty() {
            &self.policy.export_formats
        } else {
            asked_for
        };
        let tools: Vec<_> = formats.iter().copied().map(tools_for).collect();
        let outbox = self.folders.outbox();
        export_statements(scope, &mut self.store.clone(), &tools, outbox)
            .map_err(ProcessingProblem::Store)
    }

    fn allow_another_reading(&self, sources: &SourceSet) -> Result<bool, ProcessingProblem> {
        let mut readings = self
            .other_readings
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let count = readings.entry(sources.clone()).or_default();
        if *count == MOST_OTHER_READINGS {
            return Ok(false);
        }
        let intake = self.take_in()?;
        let is_discarded =
            discard_wrong_reading(sources, &intake, &self.rules(), &mut self.store.clone())
                .map_err(ProcessingProblem::Store)?;
        *count = count.saturating_add(usize::from(is_discarded));
        Ok(true)
    }

    fn rules(&self) -> AssessmentRules<'_> {
        self.ai.rules(self.policy.missing_posting_dates)
    }

    fn read_files(
        &self,
        csv_facts: &BTreeMap<Fingerprint, ConfirmedFacts>,
    ) -> Result<StatementIntake, TooManyFiles> {
        let readers = StatementReaders {
            detectors: &[&CsvStatementReader, &PdfStatementReader],
            csv: &CsvStatementReader,
            pdf: &PdfStatementReader,
            already_read: &self.already_read,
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

    fn run(&self, id: JobId, intake: StatementIntake) -> BackgroundJob {
        let mut store = self.store.clone();
        let missing_posting_dates = self.policy.missing_posting_dates;
        let ai = self.ai.clone();
        BackgroundJob::start(id, move |id| {
            run_job(
                id,
                &intake,
                &ai.rules(missing_posting_dates),
                &mut store,
                &mut |_| ControlFlow::Continue(()),
            )
            .map(drop)
        })
    }

    fn still_running_after(&self, limit: Duration) -> Result<Option<JobStatus>, ProcessingProblem> {
        let Some(id) = self.running_job() else {
            return Ok(None);
        };
        let status = self.await_job(&id, limit)?;
        Ok((status.state == JobState::Running).then_some(status))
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

fn is_finished(job: &Job) -> bool {
    job.items.iter().all(|item| item.outcome.is_some())
}
