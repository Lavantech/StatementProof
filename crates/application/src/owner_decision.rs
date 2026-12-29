use std::collections::{BTreeMap, BTreeSet};

use syncengine_domain::Fingerprint;

use crate::{
    AssessmentRules, ColumnMatch, ConfirmedColumns, ConfirmedFacts, ConfirmedStatement, ItemResult,
    ReviewCause, SourceContent, SourceSet, StatementIntake, StatementProblem, StatementRecords,
    StoreProblem, TooManyFiles, assess_group,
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

    pub(crate) fn confirmed_match(&self, names: &[String]) -> Option<ColumnMatch> {
        self.latest.values().find_map(|decision| {
            let Some(ConfirmedColumns::Matched(columns)) = &decision.csv.columns else {
                return None;
            };
            let has_the_same_names = columns.iter().map(|column| &column.name).eq(names);
            has_the_same_names.then(|| columns.iter().map(|column| column.field).collect())
        })
    }

    pub(crate) fn csv_answers_about(&self, sources: &SourceSet) -> Vec<&OwnerDecision> {
        sources
            .iter()
            .filter_map(|source| self.latest.get(&SourceSet::from([*source])))
            .filter(|decision| decision.csv != ConfirmedFacts::default())
            .collect()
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

pub fn decide<S: StatementRecords>(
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

pub fn take_back_csv_answers<S: StatementRecords>(
    sources: &SourceSet,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    store: &mut S,
) -> Result<(), StoreProblem> {
    let decisions = store.decisions()?;
    let group = intake
        .groups
        .iter()
        .find(|group| group.source_set() == *sources);
    let Some(group) = group else {
        return Ok(());
    };
    let assessment = assess_group(group, &decisions.statement_facts(sources), rules, store)?;
    if !matches!(assessment.result, ItemResult::NeedsReview(_)) {
        return Ok(());
    }
    for answered in decisions.csv_answers_about(sources) {
        store.record_decision(&OwnerDecision {
            csv: ConfirmedFacts::default(),
            ..decisions.next(&answered.sources)
        })?;
    }
    Ok(())
}

fn check_statement(
    decision: &OwnerDecision,
    intake: &StatementIntake,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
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
        Some(SourceContent::Csv(Ok(statement))) if statement.is_unreadable() => {
            Err(DecisionProblem::StillBlocked(BTreeSet::from([
                ReviewCause::CsvRowUnread,
            ])))
        }
        Some(SourceContent::Csv(Ok(_))) => Ok(()),
        Some(SourceContent::Csv(Err(StatementProblem::UnknownColumns(_)))) => {
            Err(DecisionProblem::StillBlocked(BTreeSet::from([
                ReviewCause::ColumnsUnknown,
            ])))
        }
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
