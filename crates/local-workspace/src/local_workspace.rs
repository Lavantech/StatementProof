use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use statementproof_application::{
    DecisionProblem, EarlierExports, EvidenceMemory, ExportFormat, ExportScope, OwnerDecision,
    ProposalStore, ProposedPages, RecordedStatement, StatementExport, StatementHistory,
    StatementIntake, StatementKey, StatementReview, StoreProblem, TooManyFiles,
    check_exported_files, decide, export_statements, find_earlier_exports, has_something_to_export,
    process_statements, review_statements, take_in_statements,
};
use statementproof_domain::Fingerprint;
use statementproof_export_files::OfxCsvXlsx;
use statementproof_pdf_statements::StatementReaderWithScans;
use statementproof_statement_files::{SavedFiles, StatementFolders, Workspace};
use statementproof_tesseract::Tesseract;
use statementproof_workspace_store::WorkspaceStore;

use crate::assistant_reading::AssistantReading;
use crate::{Configuration, FolderProblem, PageReading, ReadingProgress, SetupProblem};

const MOST_TIME_FOR_SCANS: Duration = Duration::from_secs(20);

#[derive(Debug, Clone)]
pub struct LocalWorkspace {
    named: Option<PathBuf>,
    pub(crate) folders: Arc<Workspace>,
    pub(crate) store: WorkspaceStore,
    configuration: Arc<Configuration>,
    reading: AssistantReading,
    already_read: Arc<EvidenceMemory>,
    most_time_for_scans: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingProblem {
    TooManyFiles,
    Store(StoreProblem),
}

impl LocalWorkspace {
    pub fn open(configuration: Configuration) -> Result<Self, SetupProblem> {
        let folders = Workspace::open(
            &configuration.statements,
            configuration.outbox.as_deref(),
            &configuration.state,
        );
        let folders = folders.map_err(SetupProblem::Folders)?;
        let store = WorkspaceStore::open(folders.state(), configuration.retention);
        let store = store.map_err(SetupProblem::State)?;
        Ok(Self {
            named: None,
            folders: Arc::new(folders),
            reading: AssistantReading::new(store.clone()),
            store,
            configuration: Arc::new(configuration),
            already_read: Arc::default(),
            most_time_for_scans: MOST_TIME_FOR_SCANS,
        })
    }

    #[must_use]
    pub fn that_reads_scans_for(self, most_time_for_scans: Duration) -> Self {
        Self {
            most_time_for_scans,
            ..self
        }
    }

    #[must_use]
    pub fn configuration(&self) -> &Configuration {
        &self.configuration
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
        let folders = StatementFolders::open(&folders, self.store.exported_files()?);
        let recorded = self.store.recorded_pdfs()?;
        let reader = StatementReaderWithScans {
            recognition: &Tesseract::new(self.configuration.tesseract.clone()),
            until: Instant::now().checked_add(self.most_time_for_scans),
        };
        take_in_statements(&folders, &reader, &self.already_read, &recorded)
            .map_err(|TooManyFiles| ProcessingProblem::TooManyFiles)
    }

    pub fn review(&self) -> Result<StatementReview, ProcessingProblem> {
        let review = review_statements(self.take_in()?, &self.configuration.rules(), &self.store)?;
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
            &self.configuration.rules(),
            &mut self.store.clone(),
        )
    }

    pub fn statements(
        &self,
        in_folder: &BTreeSet<&StatementKey>,
    ) -> Result<Vec<RecordedStatement>, ProcessingProblem> {
        let mut recorded = self.store.statements()?;
        let mut saved = SavedFiles::default();
        check_exported_files(&mut recorded, in_folder, |folder, name| {
            saved.is_gone(folder, name)
        });
        Ok(recorded)
    }

    pub fn process(&self) -> Result<StatementReview, ProcessingProblem> {
        let intake = self.take_in()?;
        self.store.forget_old_details()?;
        let rules = self.configuration.rules();
        Ok(process_statements(intake, &rules, &mut self.store.clone())?)
    }

    pub fn read_pages(
        &self,
        readings: Vec<PageReading>,
        unreadable: Vec<String>,
    ) -> Result<ReadingProgress, ProcessingProblem> {
        let intake = self.take_in()?;
        let rules = self.configuration.rules();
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
        let rules = self.configuration.rules();
        Ok(self.reading.allow_another(pdf, &intake, &rules)?)
    }

    #[must_use]
    pub fn has_something_to_export(
        &self,
        scope: ExportScope,
        recorded: &[RecordedStatement],
        asked_for: &BTreeSet<ExportFormat>,
    ) -> bool {
        has_something_to_export(scope, recorded, self.formats(asked_for))
    }

    #[must_use]
    pub fn earlier_exports<'a>(
        &self,
        scope: ExportScope,
        recorded: &'a [RecordedStatement],
        asked_for: &BTreeSet<ExportFormat>,
    ) -> Vec<EarlierExports<'a>> {
        find_earlier_exports(scope, recorded, self.formats(asked_for))
    }

    pub fn export(
        &self,
        scope: ExportScope,
        recorded: &[RecordedStatement],
        asked_for: &BTreeSet<ExportFormat>,
    ) -> Result<Vec<StatementExport>, FolderProblem> {
        if !self.has_something_to_export(scope, recorded, asked_for) {
            return Ok(Vec::new());
        }
        let outbox = self.outbox()?.ok_or(FolderProblem::NoneForExports)?;
        Ok(export_statements(
            scope,
            recorded,
            &mut self.store.clone(),
            self.formats(asked_for),
            &OfxCsvXlsx,
            &outbox,
        ))
    }

    fn formats<'a>(&'a self, asked_for: &'a BTreeSet<ExportFormat>) -> &'a BTreeSet<ExportFormat> {
        if asked_for.is_empty() {
            &self.configuration.export_formats
        } else {
            asked_for
        }
    }
}

impl From<StoreProblem> for ProcessingProblem {
    fn from(problem: StoreProblem) -> Self {
        Self::Store(problem)
    }
}
