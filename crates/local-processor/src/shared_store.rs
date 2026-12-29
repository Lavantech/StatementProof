use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use statementproof_application::{
    CategoryStore, ColumnMatch, ColumnMatchStore, DecisionStore, ItemResult, Job, JobId, JobStore,
    OwnerDecision, OwnerDecisions, ProposalStore, ProposedPages, ProposedTransaction,
    PublishedFile, RecordedStatement, SourceSet, StatementHistory, StatementKey, StatementRevision,
    StoreProblem,
};
use statementproof_domain::{Category, Currency, Fingerprint, MaskedAccount};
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

    fn recorded_from(&self, sources: &SourceSet) -> Result<Vec<StatementKey>, StoreProblem> {
        self.lock().recorded_from(sources)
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

impl ColumnMatchStore for SharedStore {
    fn proposed_match(&self, names: &[String]) -> Result<Option<ColumnMatch>, StoreProblem> {
        self.lock().proposed_match(names)
    }

    fn record_proposed_match(
        &mut self,
        names: &[String],
        proposed: &ColumnMatch,
    ) -> Result<(), StoreProblem> {
        self.lock().record_proposed_match(names, proposed)
    }
}

impl CategoryStore for SharedStore {
    fn categories(
        &self,
        statement: &StatementRevision,
    ) -> Result<BTreeMap<usize, Category>, StoreProblem> {
        self.lock().categories(statement)
    }

    fn set_categories(
        &mut self,
        statement: &StatementRevision,
        categories: &BTreeMap<usize, Option<Category>>,
    ) -> Result<(), StoreProblem> {
        self.lock().set_categories(statement, categories)
    }
}
