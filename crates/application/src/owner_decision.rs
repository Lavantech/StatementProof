use std::collections::{BTreeMap, BTreeSet};

use syncengine_domain::Fingerprint;

use crate::{
    AiProblem, Assessment, AssessmentRules, ConfirmedFacts, ConfirmedStatement, ItemOutcome,
    ItemResult, Job, JobStore, ProposalStore, ReviewCause, SourceContent, SourceSet,
    StatementGroup, StatementHistory, StatementIntake, StatementProblem, StoreProblem,
    TooManyFiles, assess_group,
};

pub trait DecisionStore {
    fn decisions(&self) -> Result<OwnerDecisions, StoreProblem>;

    fn record_decision(&mut self, decision: &OwnerDecision) -> Result<(), StoreProblem>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerDecision {
    pub sources: SourceSet,
    pub revision: u32,
    pub csv: ConfirmedFacts,
    pub statement: ConfirmedStatement,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnerDecisions {
    latest: BTreeMap<SourceSet, OwnerDecision>,
}

#[derive(Debug, Clone)]
pub struct ReviewItem {
    pub group: StatementGroup,
    pub assessment: Assessment,
    pub next_decision: OwnerDecision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecisionProblem {
    NothingDecided,
    Outdated,
    StillBlocked(BTreeSet<ReviewCause>),
    TooManyFiles,
    Store(StoreProblem),
}

impl OwnerDecisions {
    #[must_use]
    pub fn csv_facts(&self) -> BTreeMap<Fingerprint, ConfirmedFacts> {
        self.latest
            .values()
            .filter(|decision| decision.sources.len() == 1)
            .filter_map(|decision| Some((*decision.sources.first()?, decision.csv.clone())))
            .collect()
    }

    #[must_use]
    pub fn statement_facts(&self, sources: &SourceSet) -> ConfirmedStatement {
        self.latest
            .get(sources)
            .map(|decision| decision.statement.clone())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn next(&self, sources: &SourceSet) -> OwnerDecision {
        let latest = self.latest.get(sources);
        OwnerDecision {
            sources: sources.clone(),
            revision: latest.map_or(1, |decision| decision.revision.saturating_add(1)),
            csv: latest.map(|latest| latest.csv.clone()).unwrap_or_default(),
            statement: self.statement_facts(sources),
        }
    }

    fn add(&mut self, decision: OwnerDecision) {
        self.latest.insert(decision.sources.clone(), decision);
    }
}

impl FromIterator<OwnerDecision> for OwnerDecisions {
    fn from_iter<I: IntoIterator<Item = OwnerDecision>>(decisions: I) -> Self {
        let mut collected = Self::default();
        for decision in decisions {
            collected.add(decision);
        }
        collected
    }
}

pub fn review_statements<S: DecisionStore + StatementHistory + ProposalStore + JobStore>(
    intake: StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &S,
) -> Result<Vec<ReviewItem>, StoreProblem> {
    let decisions = store.decisions()?;
    let latest_job = store.latest_job()?;
    intake
        .groups
        .into_iter()
        .map(|group| {
            let sources = group.source_set();
            let confirmed = decisions.statement_facts(&sources);
            let assessment = assess_group(&group, &confirmed, rules, store)?;
            Ok(ReviewItem {
                assessment: name_ai_problem(assessment, &sources, latest_job.as_ref()),
                next_decision: decisions.next(&sources),
                group,
            })
        })
        .collect()
}

fn name_ai_problem(
    mut assessment: Assessment,
    sources: &SourceSet,
    latest_job: Option<&Job>,
) -> Assessment {
    let ItemResult::NeedsReview(causes) = &mut assessment.result else {
        return assessment;
    };
    let known_problems = [
        AiProblem::Unavailable,
        AiProblem::Refused,
        AiProblem::AnswerUnusable,
    ]
    .map(ReviewCause::from);
    let problem = latest_job
        .into_iter()
        .flat_map(|job| &job.items)
        .filter(|item| item.sources == *sources)
        .find_map(|item| match &item.outcome {
            Some(ItemOutcome::NeedsReview(causes)) => {
                known_problems.iter().find(|cause| causes.contains(cause))
            }
            _ => None,
        });
    if let Some(problem) = problem
        && causes.remove(&ReviewCause::AiReadingUnfinished)
    {
        causes.insert(*problem);
    }
    assessment
}

pub fn decide<S: DecisionStore + StatementHistory + ProposalStore>(
    decision: &OwnerDecision,
    take_in: impl FnOnce(
        &BTreeMap<Fingerprint, ConfirmedFacts>,
    ) -> Result<StatementIntake, TooManyFiles>,
    rules: &AssessmentRules<'_>,
    store: &mut S,
) -> Result<(), DecisionProblem> {
    let mut decisions = store.decisions().map_err(DecisionProblem::Store)?;
    let next = decisions.next(&decision.sources);
    if decision.revision != next.revision {
        return Err(DecisionProblem::Outdated);
    }
    let is_about_the_statement = decision.statement != next.statement;
    if !is_about_the_statement && decision.csv == next.csv {
        return Err(DecisionProblem::NothingDecided);
    }
    decisions.add(decision.clone());
    let intake =
        take_in(&decisions.csv_facts()).map_err(|TooManyFiles| DecisionProblem::TooManyFiles)?;
    if is_about_the_statement {
        check_statement(decision, &intake, rules, store)?;
    } else {
        check_csv(decision, &intake)?;
    }
    store
        .record_decision(decision)
        .map_err(|problem| match problem {
            StoreProblem::ChangedMeanwhile => DecisionProblem::Outdated,
            other => DecisionProblem::Store(other),
        })
}

fn check_statement(
    decision: &OwnerDecision,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    records: &(impl StatementHistory + ProposalStore),
) -> Result<(), DecisionProblem> {
    let group = intake
        .groups
        .iter()
        .find(|group| group.source_set() == decision.sources)
        .ok_or(DecisionProblem::Outdated)?;
    let assessment =
        assess_group(group, &decision.statement, rules, records).map_err(DecisionProblem::Store)?;
    match assessment.result {
        ItemResult::NeedsReview(causes) => Err(DecisionProblem::StillBlocked(causes)),
        ItemResult::New(_) | ItemResult::Unchanged(_) | ItemResult::Corrected(_) => Ok(()),
    }
}

fn check_csv(decision: &OwnerDecision, intake: &StatementIntake) -> Result<(), DecisionProblem> {
    let content = intake
        .groups
        .iter()
        .flat_map(|group| &group.sources)
        .find(|source| decision.sources == SourceSet::from([source.fingerprint]))
        .map(|source| &source.content);
    match content {
        Some(SourceContent::Csv(Ok(_))) => Ok(()),
        Some(SourceContent::Csv(Err(StatementProblem::NeedsConfirmation(missing))))
            if !missing.iter().any(|fact| decision.csv.answers(*fact)) =>
        {
            Ok(())
        }
        Some(_) => Err(DecisionProblem::StillBlocked(BTreeSet::from([
            ReviewCause::SourceUnreadable,
        ]))),
        None => Err(DecisionProblem::Outdated),
    }
}
