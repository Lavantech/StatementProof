use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use syncengine_application::{
    ItemResult, Job, JobId, JobStore, PublishedFile, RecordedStatement, SourceSet,
    StatementHistory, StatementRevision, StoreProblem,
};
use syncengine_domain::{Currency, MaskedAccount};
use syncengine_workspace_store::WorkspaceStore;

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

    fn lock(&self) -> MutexGuard<'_, WorkspaceStore> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl JobStore for SharedStore {
    fn start_job(&mut self, items: &[SourceSet]) -> Result<JobId, StoreProblem> {
        self.lock().start_job(items)
    }

    fn job(&self, id: &JobId) -> Result<Option<Job>, StoreProblem> {
        self.lock().job(id)
    }

    fn latest_job(&self) -> Result<Option<Job>, StoreProblem> {
        self.lock().latest_job()
    }

    fn finish_item(
        &mut self,
        job: &JobId,
        position: usize,
        result: &ItemResult,
    ) -> Result<(), StoreProblem> {
        self.lock().finish_item(job, position, result)
    }
}

impl StatementHistory for SharedStore {
    fn statements(&self) -> Result<Vec<RecordedStatement>, StoreProblem> {
        self.lock().statements()
    }

    fn statements_of(
        &self,
        account: &MaskedAccount,
        currency: Currency,
    ) -> Result<Vec<RecordedStatement>, StoreProblem> {
        self.lock().statements_of(account, currency)
    }

    fn record_export(
        &mut self,
        exported: &StatementRevision,
        positions: &BTreeSet<usize>,
        file: &PublishedFile,
    ) -> Result<(), StoreProblem> {
        self.lock().record_export(exported, positions, file)
    }
}
