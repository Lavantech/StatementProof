use std::collections::BTreeSet;

use statementproof_application::{Assessment, ReviewCause, StatementGroup};

use super::open_item::{OpenItem, Problem, causes_of};
use super::shown_text::{first_of, quoted};
use super::transactions::{as_read, as_written, differences, evidence_in};
use super::wording::{explain, name_needed};

const MOST_FILES: usize = 10;

impl OpenItem<'_> {
    pub(super) fn message(&self) -> String {
        let mut lines = vec![file_names(&self.item.group), String::new()];
        let assessment = match self.problem {
            Some(Problem::Unreadable(reason)) => {
                lines.push(format!("Nothing was saved. {reason}"));
                &self.item.assessment
            }
            Some(Problem::StillBlocked(blocked)) => {
                lines.push("Nothing was saved, because with these answers:".to_owned());
                &blocked.assessment
            }
            None => &self.item.assessment,
        };
        lines.extend(self.explanations(&causes_of(&assessment.result)));
        if self.showing.shows_transactions {
            lines.extend(self.transactions(assessment));
        }
        lines.join("\n")
    }

    fn explanations(&self, causes: &BTreeSet<ReviewCause>) -> Vec<String> {
        let asks_about_the_csv = !self.about_the_csv().is_empty();
        let mut reasons: Vec<&str> = causes
            .iter()
            .map(|cause| match cause {
                ReviewCause::SourceUnreadable => {
                    "The CSV does not say everything StatementProof needs to know."
                }
                cause => explain(*cause),
            })
            .collect();
        let asks_for_a_pdf = asks_about_the_csv
            && !self.showing.asks_about_the_csv_first
            && evidence_in(&self.item.group).is_none()
            && self.problem.is_none();
        if asks_for_a_pdf {
            reasons.push(explain(ReviewCause::PdfMissing));
        }
        let mut lines: Vec<String> = reasons
            .into_iter()
            .map(|reason| format!("- {reason}"))
            .collect();
        if let Some(unknown) = self.item.group.unknown_columns() {
            let missing: Vec<&str> = unknown.missing.iter().copied().map(name_needed).collect();
            lines.push(format!(
                "- StatementProof does not know which column holds {}. \
                A choice that is already made is only a suggestion.",
                missing.join(", ")
            ));
        }
        lines
    }

    fn transactions(&self, assessment: &Assessment) -> Vec<String> {
        let group = self.groups().next();
        let latest = group.unwrap_or(&self.item.group);
        let mut lines = differences(latest, assessment);
        if self.about_the_direction().is_some() {
            lines.extend(as_written(latest));
        } else if self.causes.contains(&ReviewCause::DirectionUnproven) {
            lines.extend(as_read(latest));
        }
        if !lines.is_empty() {
            lines.insert(0, String::new());
        }
        lines
    }
}

pub(super) fn file_names(group: &StatementGroup) -> String {
    let names = group
        .sources
        .iter()
        .map(|source| quoted(&source.file.path().display().to_string()));
    first_of(names.collect(), MOST_FILES).join(" and ")
}
