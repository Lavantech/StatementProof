use std::collections::BTreeMap;

use statementproof_domain::Fingerprint;

use crate::{
    Assessment, AssessmentRules, ConfirmedStatement, ItemResult, StatementIntake, StatementPdf,
    StatementRecords, StoreProblem, assess_pdf,
};

pub trait DecisionStore {
    fn decisions(&self) -> Result<OwnerDecisions, StoreProblem>;

    fn record_decision(&mut self, decision: &OwnerDecision) -> Result<(), StoreProblem>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerDecision {
    pub pdf: Fingerprint,
    pub revision: u32,
    pub statement: ConfirmedStatement,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnerDecisions {
    latest: BTreeMap<Fingerprint, OwnerDecision>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionProblem {
    NothingDecided,
    Outdated,
    StillBlocked(Box<BlockedStatement>),
    TooManyFiles,
    Store(StoreProblem),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockedStatement {
    pub pdf: StatementPdf,
    pub assessment: Assessment,
}

impl OwnerDecisions {
    #[must_use]
    pub fn confirmed(&self, pdf: &Fingerprint) -> ConfirmedStatement {
        self.latest
            .get(pdf)
            .map(|decision| decision.statement.clone())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn next(&self, pdf: &Fingerprint) -> OwnerDecision {
        let latest = self.latest.get(pdf);
        OwnerDecision {
            pdf: *pdf,
            revision: latest.map_or(1, |decision| decision.revision.saturating_add(1)),
            statement: self.confirmed(pdf),
        }
    }
}

impl FromIterator<OwnerDecision> for OwnerDecisions {
    fn from_iter<I: IntoIterator<Item = OwnerDecision>>(decisions: I) -> Self {
        Self {
            latest: decisions
                .into_iter()
                .map(|decision| (decision.pdf, decision))
                .collect(),
        }
    }
}

pub fn decide<S: StatementRecords>(
    decision: &OwnerDecision,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &mut S,
) -> Result<(), DecisionProblem> {
    let mut decisions = store.decisions().map_err(DecisionProblem::Store)?;
    let next = decisions.next(&decision.pdf);
    if decision.revision != next.revision {
        return Err(DecisionProblem::Outdated);
    }
    if decision.statement == next.statement {
        return Err(DecisionProblem::NothingDecided);
    }
    decisions.latest.insert(decision.pdf, decision.clone());
    let pdf = intake
        .statement(&decision.pdf)
        .ok_or(DecisionProblem::Outdated)?;
    let assessment = assess_pdf(pdf, &decisions, rules, store).map_err(DecisionProblem::Store)?;
    if matches!(assessment.result, ItemResult::NeedsReview(_)) {
        return Err(DecisionProblem::StillBlocked(Box::new(BlockedStatement {
            pdf: pdf.clone(),
            assessment,
        })));
    }
    store
        .record_decision(decision)
        .map_err(|problem| match problem {
            StoreProblem::ChangedMeanwhile => DecisionProblem::Outdated,
            other => DecisionProblem::Store(other),
        })
}
