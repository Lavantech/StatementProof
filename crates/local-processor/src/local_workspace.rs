use std::collections::{BTreeMap, BTreeSet};

use statementproof_application::{
    DecisionProblem, EvidenceMemory, ExportFormat, ExportScope, OwnerDecision, ProposalStore,
    ProposedPages, RecordedStatement, StatementExport, StatementHistory, StatementIntake,
    StatementReview, StoreProblem, TooManyFiles, decide, export_statements, process_statements,
    review_statements, take_in_statements,
};
use statementproof_domain::Fingerprint;
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_statement_files::Workspace;

use crate::assistant_reading::AssistantReading;
use crate::export_tools::tools_for;
use crate::shared_store::SharedStore;
use crate::{PageReading, ReadingProgress, WorkspacePolicy};

#[derive(Debug)]
pub struct LocalWorkspace {
    folders: Workspace,
    store: SharedStore,
    policy: WorkspacePolicy,
    reading: AssistantReading,
    already_read: EvidenceMemory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingProblem {
    TooManyFiles,
    Store(StoreProblem),
}

impl LocalWorkspace {
    pub(crate) fn new(folders: Workspace, store: SharedStore, policy: WorkspacePolicy) -> Self {
        Self {
            folders,
            reading: AssistantReading::new(store.clone()),
            store,
            policy,
            already_read: EvidenceMemory::default(),
        }
    }

    pub fn take_in(&self) -> Result<StatementIntake, ProcessingProblem> {
        self.read_files()
            .map_err(|TooManyFiles| ProcessingProblem::TooManyFiles)
    }

    pub fn review(&self) -> Result<StatementReview, ProcessingProblem> {
        review_statements(self.take_in()?, &self.policy.rules(), &self.store)
            .map_err(ProcessingProblem::Store)
    }

    pub fn decide(&self, decision: &OwnerDecision) -> Result<(), DecisionProblem> {
        let intake = self
            .read_files()
            .map_err(|TooManyFiles| DecisionProblem::TooManyFiles)?;
        decide(
            decision,
            &intake,
            &self.policy.rules(),
            &mut self.store.clone(),
        )
    }

    pub fn statements(&self) -> Result<Vec<RecordedStatement>, ProcessingProblem> {
        self.store.statements().map_err(ProcessingProblem::Store)
    }

    pub fn process(&self) -> Result<StatementReview, ProcessingProblem> {
        let intake = self.take_in()?;
        self.store
            .forget_old_details()
            .and_then(|()| {
                process_statements(intake, &self.policy.rules(), &mut self.store.clone())
            })
            .map_err(ProcessingProblem::Store)
    }

    pub fn read_pages(
        &self,
        readings: Vec<PageReading>,
        unreadable: Vec<String>,
    ) -> Result<ReadingProgress, ProcessingProblem> {
        self.reading
            .go_on(&self.take_in()?, &self.policy.rules(), readings, unreadable)
            .map_err(ProcessingProblem::Store)
    }

    pub fn pages_waiting(
        &self,
        review: &StatementReview,
    ) -> Result<BTreeMap<Fingerprint, usize>, ProcessingProblem> {
        self.reading
            .pages_waiting(review)
            .map_err(ProcessingProblem::Store)
    }

    pub fn reading_of(&self, pdf: &Fingerprint) -> Result<ProposedPages, ProcessingProblem> {
        self.store.proposals(pdf).map_err(ProcessingProblem::Store)
    }

    pub fn allow_another_reading(&self, pdf: Fingerprint) -> Result<bool, ProcessingProblem> {
        self.reading
            .allow_another(pdf, &self.take_in()?, &self.policy.rules())
            .map_err(ProcessingProblem::Store)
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

    fn read_files(&self) -> Result<StatementIntake, TooManyFiles> {
        take_in_statements(
            self.folders.statements(),
            &PdfStatementReader,
            &self.already_read,
        )
    }
}
