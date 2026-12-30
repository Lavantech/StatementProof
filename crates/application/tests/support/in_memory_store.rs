use std::collections::{BTreeMap, BTreeSet};

use statementproof_application::{
    ColumnMatch, ColumnMatchStore, DecisionStore, ExportFormat, ItemOutcome, ItemResult, Job,
    JobId, JobItem, JobStore, OwnerDecision, OwnerDecisions, ProposalStore, ProposedPages,
    ProposedTransaction, PublishedFile, RecordedStatement, SourceSet, StatementHistory,
    StatementKey, StatementRevision, StoreProblem, VerifiedStatement,
};
use statementproof_domain::{Fingerprint, MaskedAccount, StatementPeriod};

pub(crate) const JOB: &str = "0123456789abcdef0123456789abcdef";

type OtherProgram = Box<dyn FnOnce(&mut InMemoryStore, usize)>;

#[derive(Default)]
pub(crate) struct InMemoryStore {
    pub(crate) recorded: Vec<RecordedStatement>,
    pub(crate) exports: Vec<(StatementRevision, ExportFormat, BTreeSet<usize>)>,
    pub(crate) job: Option<Job>,
    pub(crate) fails_at: Option<usize>,
    pub(crate) other_program: Option<OtherProgram>,
    pub(crate) decisions: Vec<OwnerDecision>,
    pub(crate) decision_problem: Option<StoreProblem>,
    pub(crate) history_problem: Option<StoreProblem>,
    pub(crate) next_export_problem: Option<StoreProblem>,
    pub(crate) proposed: BTreeMap<Fingerprint, ProposedPages>,
    pub(crate) matches: BTreeMap<Vec<String>, ColumnMatch>,
}

impl InMemoryStore {
    fn insert(&mut self, statement: &VerifiedStatement, revision: u32, changed: &BTreeSet<usize>) {
        let contents = statement.contents();
        let mut earlier = self.recorded.iter();
        let earlier = earlier.find(|recorded| recorded.revision.key == contents.key);
        let mut exported = earlier
            .map(|recorded| recorded.exported.clone())
            .unwrap_or_default();
        for positions in exported.values_mut() {
            positions.retain(|position| !changed.contains(position));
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
            details: Some(statement.clone()),
            exported,
        });
    }
}

impl StatementHistory for InMemoryStore {
    fn statements(&self) -> Result<Vec<RecordedStatement>, StoreProblem> {
        Ok(self.recorded.clone())
    }

    fn statements_sharing_days(
        &self,
        account: &MaskedAccount,
        period: StatementPeriod,
    ) -> Result<Vec<RecordedStatement>, StoreProblem> {
        if let Some(problem) = self.history_problem {
            return Err(problem);
        }
        let mut statements = self.recorded.clone();
        statements.retain(|recorded| {
            let key = &recorded.revision.key;
            key.account == *account && key.period.overlaps(period)
        });
        Ok(statements)
    }

    fn bank_ids_outside(&self, statement: &StatementKey) -> Result<BTreeSet<String>, StoreProblem> {
        let ids = self
            .recorded
            .iter()
            .filter(|recorded| recorded.revision.key != *statement)
            .filter_map(|recorded| recorded.details.as_ref())
            .flat_map(|statement| &statement.contents().transactions)
            .filter_map(|transaction| transaction.bank_id.clone());
        Ok(ids.collect())
    }

    fn recorded_from(&self, sources: &SourceSet) -> Result<Vec<StatementKey>, StoreProblem> {
        let items = self.job.iter().flat_map(|job| &job.items);
        let keys = items
            .filter(|item| !item.sources.is_disjoint(sources))
            .filter_map(|item| match item.outcome.as_ref()? {
                ItemOutcome::Recorded(key)
                | ItemOutcome::Unchanged(key)
                | ItemOutcome::Corrected(key) => Some(key.clone()),
                ItemOutcome::NeedsReview(_) => None,
            });
        Ok(keys.collect())
    }

    fn record_export(
        &mut self,
        exported: &StatementRevision,
        format: ExportFormat,
        positions: &BTreeSet<usize>,
        _: &PublishedFile,
    ) -> Result<(), StoreProblem> {
        if let Some(problem) = self.next_export_problem.take() {
            return Err(problem);
        }
        self.exports
            .push((exported.clone(), format, positions.clone()));
        for recorded in &mut self.recorded {
            if recorded.revision == *exported {
                let known = recorded.exported.entry(format).or_default();
                known.extend(positions);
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

    fn record_proposals(
        &mut self,
        pdf: &Fingerprint,
        page: usize,
        proposals: &[ProposedTransaction],
    ) -> Result<(), StoreProblem> {
        let pages = self.proposed.entry(*pdf).or_default();
        pages.insert(page, proposals.to_vec());
        Ok(())
    }

    fn discard_proposals(&mut self, pdf: &Fingerprint) -> Result<(), StoreProblem> {
        self.proposed.remove(pdf);
        Ok(())
    }
}

impl ColumnMatchStore for InMemoryStore {
    fn proposed_match(&self, names: &[String]) -> Result<Option<ColumnMatch>, StoreProblem> {
        Ok(self.matches.get(names).cloned())
    }

    fn record_proposed_match(
        &mut self,
        names: &[String],
        proposed: &ColumnMatch,
    ) -> Result<(), StoreProblem> {
        self.matches.insert(names.to_vec(), proposed.clone());
        Ok(())
    }
}

impl JobStore for InMemoryStore {
    fn start_job(&mut self, items: &[SourceSet]) -> Result<JobId, StoreProblem> {
        let id = JobId::parse(JOB).unwrap();
        let items = items.iter().map(|sources| JobItem {
            sources: sources.clone(),
            outcome: None,
        });
        self.job = Some(Job {
            id: id.clone(),
            items: items.collect(),
        });
        Ok(id)
    }

    fn job(&self, id: &JobId) -> Result<Option<Job>, StoreProblem> {
        Ok(self.job.clone().filter(|job| job.id == *id))
    }

    fn latest_job(&self) -> Result<Option<Job>, StoreProblem> {
        Ok(self.job.clone())
    }

    fn finish_item(
        &mut self,
        _: &JobId,
        position: usize,
        result: &ItemResult,
    ) -> Result<(), StoreProblem> {
        if self.fails_at == Some(position) {
            return Err(StoreProblem::Unavailable);
        }
        if let Some(other_program) = self.other_program.take() {
            other_program(self, position);
            return Err(StoreProblem::ChangedMeanwhile);
        }
        let outcome = match result {
            ItemResult::New(statement) => {
                let contents = statement.contents();
                self.insert(statement, 1, &BTreeSet::new());
                ItemOutcome::Recorded(contents.key.clone())
            }
            ItemResult::Unchanged(key) => ItemOutcome::Unchanged(key.clone()),
            ItemResult::Corrected(correction) => {
                self.insert(
                    &correction.statement,
                    correction.corrects.revision + 1,
                    &correction.changed,
                );
                ItemOutcome::Corrected(correction.corrects.key.clone())
            }
            ItemResult::NeedsReview(causes) => ItemOutcome::NeedsReview(causes.clone()),
        };
        self.job.as_mut().unwrap().items[position].outcome = Some(outcome);
        Ok(())
    }
}
