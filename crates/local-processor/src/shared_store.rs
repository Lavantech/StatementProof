use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use statementproof_application::{
    DecisionStore, ExportFormat, ItemResult, OwnerDecision, OwnerDecisions, ProposalStore,
    ProposedPages, ProposedTransaction, PublishedFile, RecordedStatement, StatementHistory,
    StatementKey, StatementRevision, StoreProblem,
};
use statementproof_domain::{Fingerprint, MaskedAccount, StatementPeriod};
use statementproof_workspace_store::WorkspaceStore;

#[derive(Debug, Clone)]
pub(crate) struct SharedStore {
    store: Arc<Mutex<WorkspaceStore>>,
}

impl SharedStore {
    pub(crate) fn new(store: WorkspaceStore) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
        }
    }

    pub(crate) fn permitted_folders(&self) -> Result<BTreeSet<PathBuf>, StoreProblem> {
        self.lock().permitted_folders()
    }

    pub(crate) fn permit_folder(&self, real_path: &Path) -> Result<(), StoreProblem> {
        self.lock().permit_folder(real_path)
    }

    pub(crate) fn forget_folder(&self, real_path: &Path) -> Result<bool, StoreProblem> {
        self.lock().forget_folder(real_path)
    }

    pub(crate) fn forget_old_details(&self) -> Result<(), StoreProblem> {
        self.lock().forget_old_details()
    }

    fn lock(&self) -> MutexGuard<'_, WorkspaceStore> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl StatementHistory for SharedStore {
    fn statements(&self) -> Result<Vec<RecordedStatement>, StoreProblem> {
        self.lock().statements()
    }

    fn statements_sharing_days(
        &self,
        account: &MaskedAccount,
        period: StatementPeriod,
    ) -> Result<Vec<RecordedStatement>, StoreProblem> {
        self.lock().statements_sharing_days(account, period)
    }

    fn bank_ids_outside(&self, statement: &StatementKey) -> Result<BTreeSet<String>, StoreProblem> {
        self.lock().bank_ids_outside(statement)
    }

    fn record_result(
        &mut self,
        pdf: &Fingerprint,
        result: &ItemResult,
    ) -> Result<(), StoreProblem> {
        self.lock().record_result(pdf, result)
    }

    fn record_export(
        &mut self,
        exported: &StatementRevision,
        format: ExportFormat,
        positions: &BTreeSet<usize>,
        file: &PublishedFile,
    ) -> Result<(), StoreProblem> {
        self.lock().record_export(exported, format, positions, file)
    }
}

impl DecisionStore for SharedStore {
    fn decisions(&self) -> Result<OwnerDecisions, StoreProblem> {
        self.lock().decisions()
    }

    fn record_decision(&mut self, decision: &OwnerDecision) -> Result<(), StoreProblem> {
        self.lock().record_decision(decision)
    }
}

impl ProposalStore for SharedStore {
    fn proposals(&self, pdf: &Fingerprint) -> Result<ProposedPages, StoreProblem> {
        self.lock().proposals(pdf)
    }

    fn record_proposals(
        &mut self,
        pdf: &Fingerprint,
        page: usize,
        proposals: &[ProposedTransaction],
    ) -> Result<(), StoreProblem> {
        self.lock().record_proposals(pdf, page, proposals)
    }

    fn discard_proposals(&mut self, pdf: &Fingerprint) -> Result<(), StoreProblem> {
        self.lock().discard_proposals(pdf)
    }
}
