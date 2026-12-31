use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use statementproof_application::{
    DecisionProblem, EvidenceMemory, ExportFormat, ExportScope, OwnerDecision, ProposalStore,
    ProposedPages, RecordedStatement, StatementExport, StatementHistory, StatementIntake,
    StatementReview, StoreProblem, TooManyFiles, decide, export_statements, process_statements,
    review_statements, take_in_statements,
};
use statementproof_domain::Fingerprint;
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_statement_files::{StatementFolders, Workspace};

use crate::assistant_reading::AssistantReading;
use crate::export_tools::tools_for;
use crate::shared_store::SharedStore;
use crate::{PageReading, ReadingProgress, WorkspacePolicy};

#[derive(Debug, Clone)]
pub struct LocalWorkspace {
    named: Option<PathBuf>,
    folders: Arc<Workspace>,
    store: SharedStore,
    policy: WorkspacePolicy,
    reading: AssistantReading,
    already_read: Arc<EvidenceMemory>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingProblem {
    TooManyFiles,
    Store(StoreProblem),
}

impl LocalWorkspace {
    pub(crate) fn new(folders: Workspace, store: SharedStore, policy: WorkspacePolicy) -> Self {
        Self {
            named: None,
            folders: Arc::new(folders),
            reading: AssistantReading::new(store.clone()),
            store,
            policy,
            already_read: Arc::default(),
        }
    }

    pub(crate) fn limited_to(&self, folder: PathBuf) -> Self {
        Self {
            named: Some(folder),
            ..self.clone()
        }
    }

    pub fn permissions(&self) -> Result<BTreeSet<PathBuf>, StoreProblem> {
        self.store.permitted_folders()
    }

    pub fn permit(&self, real_path: &Path) -> Result<(), StoreProblem> {
        self.store.permit_folder(real_path)
    }

    pub fn take_back_permission(&self, real_path: &Path) -> Result<bool, StoreProblem> {
        self.store.forget_folder(real_path)
    }

    pub(crate) fn permitted_folders(&self) -> Result<BTreeSet<PathBuf>, StoreProblem> {
        let mut folders = self.permissions()?;
        folders.retain(|folder| self.may_use(folder));
        folders.extend(self.folders.statements().iter().cloned());
        Ok(folders)
    }

    pub(crate) fn may_use(&self, real_path: &Path) -> bool {
        self.folders.may_use(real_path)
    }

    pub fn take_in(&self) -> Result<StatementIntake, ProcessingProblem> {
        let folders = match &self.named {
            Some(folder) => BTreeSet::from([folder.clone()]),
            None => self.permitted_folders()?,
        };
        let folders = StatementFolders::open(&folders);
        take_in_statements(&folders, &PdfStatementReader, &self.already_read)
            .map_err(|TooManyFiles| ProcessingProblem::TooManyFiles)
    }

    pub fn review(&self) -> Result<StatementReview, ProcessingProblem> {
        let review = review_statements(self.take_in()?, &self.policy.rules(), &self.store)?;
        Ok(review)
    }

    pub fn decide(&self, decision: &OwnerDecision) -> Result<(), DecisionProblem> {
        let intake = self.take_in().map_err(|problem| match problem {
            ProcessingProblem::TooManyFiles => DecisionProblem::TooManyFiles,
            ProcessingProblem::Store(problem) => DecisionProblem::Store(problem),
        })?;
        decide(
            decision,
            &intake,
            &self.policy.rules(),
            &mut self.store.clone(),
        )
    }

    pub fn statements(&self) -> Result<Vec<RecordedStatement>, ProcessingProblem> {
        Ok(self.store.statements()?)
    }

    pub fn process(&self) -> Result<StatementReview, ProcessingProblem> {
        let intake = self.take_in()?;
        self.store.forget_old_details()?;
        let rules = self.policy.rules();
        Ok(process_statements(intake, &rules, &mut self.store.clone())?)
    }

    pub fn read_pages(
        &self,
        readings: Vec<PageReading>,
        unreadable: Vec<String>,
    ) -> Result<ReadingProgress, ProcessingProblem> {
        let intake = self.take_in()?;
        let rules = self.policy.rules();
        Ok(self.reading.go_on(&intake, &rules, readings, unreadable)?)
    }

    pub fn pages_waiting(
        &self,
        review: &StatementReview,
    ) -> Result<BTreeMap<Fingerprint, usize>, ProcessingProblem> {
        Ok(self.reading.pages_waiting(review)?)
    }

    pub fn reading_of(&self, pdf: &Fingerprint) -> Result<ProposedPages, ProcessingProblem> {
        Ok(self.store.proposals(pdf)?)
    }

    pub fn allow_another_reading(&self, pdf: Fingerprint) -> Result<bool, ProcessingProblem> {
        let intake = self.take_in()?;
        let rules = self.policy.rules();
        Ok(self.reading.allow_another(pdf, &intake, &rules)?)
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
        let mut store = self.store.clone();
        Ok(export_statements(scope, &mut store, &tools, outbox)?)
    }
}

impl From<StoreProblem> for ProcessingProblem {
    fn from(problem: StoreProblem) -> Self {
        Self::Store(problem)
    }
}
