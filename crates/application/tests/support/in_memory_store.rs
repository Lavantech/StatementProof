use std::collections::{BTreeMap, BTreeSet};

use statementproof_application::{
    DecisionStore, ExportFormat, FileState, ItemResult, OwnerDecision, OwnerDecisions,
    ProposalStore, ProposedPages, ProposedTransaction, PublishedFile, RecordedBalances,
    RecordedExport, RecordedStatement, StatementHistory, StatementKey, StatementRevision,
    StoreProblem, VerifiedStatement,
};
use statementproof_domain::{Currency, Fingerprint, MaskedAccount, StatementPeriod};

type OtherProgram = Box<dyn FnOnce(&mut InMemoryStore)>;

#[derive(Default)]
pub(crate) struct InMemoryStore {
    pub(crate) recorded: Vec<RecordedStatement>,
    pub(crate) details: BTreeMap<StatementKey, VerifiedStatement>,
    pub(crate) recorded_pdfs: BTreeMap<Fingerprint, StatementKey>,
    pub(crate) exports: Vec<(StatementRevision, ExportFormat, BTreeSet<usize>)>,
    pub(crate) fails_at: Option<Fingerprint>,
    pub(crate) other_program: Option<OtherProgram>,
    pub(crate) decisions: Vec<OwnerDecision>,
    pub(crate) decision_problem: Option<StoreProblem>,
    pub(crate) history_problem: Option<StoreProblem>,
    pub(crate) details_problem: Option<StoreProblem>,
    pub(crate) next_export_problem: Option<StoreProblem>,
    pub(crate) proposed: BTreeMap<Fingerprint, ProposedPages>,
    pub(crate) proposal_problem: Option<StoreProblem>,
    pub(crate) read_meanwhile: Option<Vec<ProposedTransaction>>,
}

impl InMemoryStore {
    fn insert(&mut self, statement: &VerifiedStatement, revision: u32, changed: &BTreeSet<usize>) {
        let contents = statement.contents();
        let mut earlier = self.recorded.iter();
        let earlier = earlier.find(|recorded| recorded.revision.key == contents.key);
        let mut exports = earlier
            .map(|recorded| recorded.exports.clone())
            .unwrap_or_default();
        for export in &mut exports {
            export
                .positions
                .retain(|position| !changed.contains(position));
        }
        self.recorded
            .retain(|recorded| recorded.revision.key != contents.key);
        self.recorded.push(RecordedStatement {
            revision: StatementRevision {
                key: contents.key.clone(),
                revision,
            },
            opening_balance: contents.opening_balance,
            closing_balance: contents.closing_balance,
            transactions: Some(contents.transactions.len()),
            exports,
        });
        self.details.insert(contents.key.clone(), statement.clone());
    }

    pub(crate) fn holding(statements: &[VerifiedStatement]) -> Self {
        let mut store = Self::default();
        for statement in statements {
            store.hold(statement);
        }
        store
    }

    pub(crate) fn hold(&mut self, statement: &VerifiedStatement) {
        self.insert(statement, 1, &BTreeSet::new());
    }

    pub(crate) fn forget_details(&mut self) {
        self.details.clear();
        for recorded in &mut self.recorded {
            recorded.transactions = None;
        }
    }
}

impl StatementHistory for InMemoryStore {
    fn statements(&self) -> Result<Vec<RecordedStatement>, StoreProblem> {
        Ok(self.recorded.clone())
    }

    fn details(
        &self,
        statement: &StatementRevision,
    ) -> Result<Option<VerifiedStatement>, StoreProblem> {
        if let Some(problem) = self.details_problem {
            return Err(problem);
        }
        Ok(self.details.get(&statement.key).cloned())
    }

    fn balances_sharing_days(
        &self,
        account: &MaskedAccount,
        period: StatementPeriod,
    ) -> Result<Vec<RecordedBalances>, StoreProblem> {
        if let Some(problem) = self.history_problem {
            return Err(problem);
        }
        let shares_days = |recorded: &&RecordedStatement| {
            let key = &recorded.revision.key;
            key.account == *account && key.period.overlaps(period)
        };
        let balances = self.recorded.iter().filter(shares_days);
        let balances = balances.map(|recorded| RecordedBalances {
            revision: recorded.revision.clone(),
            opening_balance: recorded.opening_balance,
            closing_balance: recorded.closing_balance,
            is_forgotten: recorded.transactions.is_none(),
        });
        Ok(balances.collect())
    }

    fn recorded_currencies(
        &self,
        account: &MaskedAccount,
    ) -> Result<BTreeSet<Currency>, StoreProblem> {
        let keys = self.recorded.iter().map(|recorded| &recorded.revision.key);
        let of_the_account = keys.filter(|key| key.account == *account);
        Ok(of_the_account.map(|key| key.currency).collect())
    }

    fn recorded_pdfs(&self) -> Result<BTreeMap<Fingerprint, StatementKey>, StoreProblem> {
        Ok(self.recorded_pdfs.clone())
    }

    fn bank_ids_outside(&self, statement: &StatementKey) -> Result<BTreeSet<String>, StoreProblem> {
        let ids = self
            .details
            .iter()
            .filter(|(key, _)| *key != statement)
            .flat_map(|(_, statement)| &statement.contents().transactions)
            .filter_map(|transaction| transaction.bank_id.clone());
        Ok(ids.collect())
    }

    fn record_result(
        &mut self,
        pdf: &Fingerprint,
        result: &ItemResult,
    ) -> Result<(), StoreProblem> {
        if self.fails_at == Some(*pdf) {
            return Err(StoreProblem::Unavailable);
        }
        if let Some(other_program) = self.other_program.take() {
            other_program(self);
            return Err(StoreProblem::ChangedMeanwhile);
        }
        match result {
            ItemResult::New(statement) => self.insert(statement, 1, &BTreeSet::new()),
            ItemResult::Corrected(correction) => self.insert(
                &correction.statement,
                correction.corrects.revision + 1,
                &correction.changed,
            ),
            ItemResult::Unchanged(_) | ItemResult::NeedsReview(_) => {}
        }
        Ok(())
    }

    fn record_export(
        &mut self,
        exported: &StatementRevision,
        format: ExportFormat,
        positions: &BTreeSet<usize>,
        file: &PublishedFile,
    ) -> Result<(), StoreProblem> {
        if let Some(problem) = self.next_export_problem.take() {
            return Err(problem);
        }
        self.exports
            .push((exported.clone(), format, positions.clone()));
        for recorded in &mut self.recorded {
            if recorded.revision == *exported {
                recorded.exports.push(RecordedExport {
                    format,
                    folder: Some(file.folder.clone()),
                    file_name: file.name.clone(),
                    positions: positions.clone(),
                    state: FileState::NotChecked,
                });
            }
        }
        Ok(())
    }
}

impl DecisionStore for InMemoryStore {
    fn decisions(&self) -> Result<OwnerDecisions, StoreProblem> {
        Ok(self.decisions.iter().cloned().collect())
    }

    fn record_decision(&mut self, decision: &OwnerDecision) -> Result<(), StoreProblem> {
        if let Some(problem) = self.decision_problem {
            return Err(problem);
        }
        self.decisions.push(decision.clone());
        Ok(())
    }
}

impl ProposalStore for InMemoryStore {
    fn proposals(&self, pdf: &Fingerprint) -> Result<ProposedPages, StoreProblem> {
        Ok(self.proposed.get(pdf).cloned().unwrap_or_default())
    }

    fn pages_read(&self, pdf: &Fingerprint) -> Result<BTreeSet<usize>, StoreProblem> {
        Ok(self.proposals(pdf)?.into_keys().collect())
    }

    fn record_proposals(
        &mut self,
        pdf: &Fingerprint,
        page: usize,
        proposals: &[ProposedTransaction],
    ) -> Result<(), StoreProblem> {
        if let Some(problem) = self.proposal_problem {
            return Err(problem);
        }
        let pages = self.proposed.entry(*pdf).or_default();
        if let Some(proposals) = self.read_meanwhile.take() {
            pages.insert(page, proposals);
        }
        if pages.contains_key(&page) {
            return Err(StoreProblem::ChangedMeanwhile);
        }
        pages.insert(page, proposals.to_vec());
        Ok(())
    }

    fn discard_proposals(&mut self, pdf: &Fingerprint) -> Result<(), StoreProblem> {
        self.proposed.remove(pdf);
        Ok(())
    }
}
