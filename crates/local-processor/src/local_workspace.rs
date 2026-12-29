use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use syncengine_application::{
    CategoryStore, ConfirmedFacts, DecisionProblem, DecisionStore, ExportScope, ExportTools, Job,
    JobId, JobProblem, JobStore, OwnerDecision, RecordedStatement, ReviewItem, SourceSet,
    StatementExport, StatementHistory, StatementIntake, StatementReaders, StatementRevision,
    StoreProblem, TooManyFiles, decide, discard_wrong_reading, export_statements,
    review_statements, run_job, start_job, take_back_csv_answers, take_in_statements,
};
use syncengine_csv_statements::CsvStatementReader;
use syncengine_domain::{Category, Fingerprint};
use syncengine_ofx_export::{OfxReader, OfxWriter};
use syncengine_pdf_statements::PdfStatementReader;
use syncengine_statement_files::Workspace;

use crate::WorkspacePolicy;
use crate::shared_store::SharedStore;
use crate::workspace_ai::WorkspaceAi;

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
    thread: JoinHandle<Result<ControlFlow<()>, JobProblem>>,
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

    pub fn review(&self) -> Result<Vec<ReviewItem>, ProcessingProblem> {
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

    #[must_use]
    pub fn category_names(&self) -> &BTreeSet<Category> {
        &self.policy.categories
    }

    pub fn categories(
        &self,
        statement: &StatementRevision,
    ) -> Result<BTreeMap<usize, Category>, ProcessingProblem> {
        let mut categories = self
            .store
            .categories(statement)
            .map_err(ProcessingProblem::Store)?;
        categories.retain(|_, category| self.policy.categories.contains(category));
        Ok(categories)
    }

    pub fn set_categories(
        &self,
        statement: &StatementRevision,
        categories: &BTreeMap<usize, Option<Category>>,
    ) -> Result<(), ProcessingProblem> {
        self.store
            .clone()
            .set_categories(statement, categories)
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
            let state = if is_finished(&job) {
                JobState::Finished
            } else if running.as_ref() == Some(&job.id) {
                JobState::Running
            } else {
                JobState::Interrupted
            };
            JobStatus { job, state }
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
        let thread = thread::spawn(move || {
            run_job(
                &job,
                &intake,
                &ai.rules(missing_posting_dates),
                &mut store,
                &mut |_| ControlFlow::Continue(()),
            )
        });
        BackgroundJob { id, thread }
    }

    fn running_job(&self) -> Option<JobId> {
        let background = self.background();
        background
            .as_ref()
            .and_then(BackgroundJob::running)
            .cloned()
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
}

fn is_finished(job: &Job) -> bool {
    job.items.iter().all(|item| item.outcome.is_some())
}
