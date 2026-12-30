use std::collections::{BTreeMap, BTreeSet};

use statementproof_domain::{Fingerprint, SourceSign};

use crate::assessment::blocked;
use crate::reconciliation::unread_rows;
use crate::{
    Assessment, AssessmentRules, ColumnMatch, Confirmation, ConfirmedColumns, ConfirmedFacts,
    ConfirmedStatement, ExportBlocker, ItemResult, ReviewCause, SourceContent, SourceSet,
    StatementGroup, StatementIntake, StatementProblem, StatementRecords, StoreProblem,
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
    latest_matches: BTreeMap<Vec<String>, ColumnMatch>,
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
    pub group: StatementGroup,
    pub assessment: Assessment,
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

    pub(crate) fn confirmed_match(&self, names: &[String]) -> Option<&ColumnMatch> {
        self.latest_matches.get(names)
    }

    pub(crate) fn csv_answers_about(&self, sources: &SourceSet) -> Vec<&OwnerDecision> {
        sources
            .iter()
            .filter_map(|source| self.latest.get(&SourceSet::from([*source])))
            .filter(|decision| decision.csv != ConfirmedFacts::default())
            .collect()
    }

    pub(crate) fn source_sign(&self, sources: &SourceSet) -> Option<SourceSign> {
        self.latest.get(sources)?.csv.source_sign
    }

    pub(crate) fn rests_on_answered_columns(&self, sources: &SourceSet) -> bool {
        self.source_sign(sources).is_none()
            && self.csv_answers_about(sources).into_iter().any(|decision| {
                decision.csv.columns.is_some() && decision.csv.source_sign.is_none()
            })
    }

    fn add(&mut self, decision: OwnerDecision) {
        if let Some(ConfirmedColumns::Matched(columns)) = &decision.csv.columns {
            self.latest_matches.insert(
                columns.iter().map(|column| column.name.clone()).collect(),
                columns.iter().map(|column| column.field).collect(),
            );
        }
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
    if decision.statement == next.statement && decision.csv == next.csv {
        return Err(DecisionProblem::NothingDecided);
    }
    decisions.add(decision.clone());
    let intake =
        take_in(&decisions.csv_facts()).map_err(|TooManyFiles| DecisionProblem::TooManyFiles)?;
    let is_only_about_a_csv =
        decision.sources.len() == 1 && decision.statement == ConfirmedStatement::default();
    if is_only_about_a_csv {
        check_csv(decision, intake)?;
    } else {
        check_statement(&decision.sources, intake, &decisions, rules, store)?;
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
    let assessment = assess_group(group, &decisions, rules, store)?;
    if !matches!(assessment.result, ItemResult::NeedsReview(_)) {
        return Ok(());
    }
    let mut answered: BTreeSet<&SourceSet> = decisions
        .csv_answers_about(sources)
        .into_iter()
        .map(|decision| &decision.sources)
        .collect();
    let confirmed = decisions.statement_facts(sources).confirmations;
    if confirmed.contains(&Confirmation::Direction) || decisions.source_sign(sources).is_some() {
        answered.insert(sources);
    }
    for sources in answered {
        let mut decision = decisions.next(sources);
        decision.csv = ConfirmedFacts::default();
        decision
            .statement
            .confirmations
            .remove(&Confirmation::Direction);
        store.record_decision(&decision)?;
    }
    Ok(())
}

fn check_statement(
    sources: &SourceSet,
    intake: StatementIntake,
    decisions: &OwnerDecisions,
    rules: &AssessmentRules<'_>,
    records: &impl StatementRecords,
) -> Result<(), DecisionProblem> {
    let group = intake
        .groups
        .into_iter()
        .find(|group| group.source_set() == *sources)
        .ok_or(DecisionProblem::Outdated)?;
    let assessment =
        assess_group(&group, decisions, rules, records).map_err(DecisionProblem::Store)?;
    match assessment.result {
        ItemResult::NeedsReview(_) => Err(still_blocked(group, assessment)),
        ItemResult::New(_) | ItemResult::Unchanged(_) | ItemResult::Corrected(_) => Ok(()),
    }
}

fn check_csv(decision: &OwnerDecision, intake: StatementIntake) -> Result<(), DecisionProblem> {
    let found = intake.groups.into_iter().find_map(|group| {
        let mut sources = group.sources.iter();
        let source =
            sources.find(|source| decision.sources == SourceSet::from([source.fingerprint]))?;
        Some((source.content.clone(), group))
    });
    let (content, group) = found.ok_or(DecisionProblem::Outdated)?;
    if let Some(statement) = content.statement() {
        if !statement.is_unreadable() {
            return Ok(());
        }
        let blockers = unread_rows(statement).map(ExportBlocker::Disagreement);
        let assessment = Assessment {
            blockers: blockers.collect(),
            ..blocked(ReviewCause::CsvRowUnread)
        };
        return Err(still_blocked(group, assessment));
    }
    let cause = match content {
        SourceContent::Csv(Err(StatementProblem::NeedsConfirmation(missing)))
            if !missing.iter().any(|fact| decision.csv.answers(*fact)) =>
        {
            return Ok(());
        }
        SourceContent::Csv(Err(StatementProblem::UnknownColumns(_))) => ReviewCause::ColumnsUnknown,
        _ => ReviewCause::SourceUnreadable,
    };
    Err(still_blocked(group, blocked(cause)))
}

fn still_blocked(group: StatementGroup, assessment: Assessment) -> DecisionProblem {
    DecisionProblem::StillBlocked(Box::new(BlockedStatement { group, assessment }))
}
