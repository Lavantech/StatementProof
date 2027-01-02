use statementproof_application::ReviewCause::BalanceChangeDiffers;
use statementproof_application::{Assessment, StatementPdf};

use super::open_item::{OpenItem, Problem, causes_of};
use super::shown_text::quoted;
use super::transactions::to_look_at;
use super::wording::explain;

const SCAN_THAT_DOES_NOT_ADD_UP: &str = "This PDF is a scan, and one misread character is enough \
    for that. If the balances below are right, scan the paper again with 400 dpi or more.";

impl OpenItem<'_> {
    pub(super) fn message(&self) -> String {
        let mut lines = vec![file_name(&self.item.pdf), String::new()];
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
        lines.extend(explanations(assessment));
        if self.is_a_scan() && causes_of(&assessment.result).contains(&BalanceChangeDiffers) {
            lines.push(SCAN_THAT_DOES_NOT_ADD_UP.to_owned());
        }
        if self.shows_transactions {
            lines.extend(transactions(&self.item.pdf, assessment));
        }
        lines.join("\n")
    }
}

fn explanations(assessment: &Assessment) -> impl Iterator<Item = String> {
    causes_of(&assessment.result)
        .into_iter()
        .map(|cause| format!("- {}", explain(cause)))
}

fn transactions(pdf: &StatementPdf, assessment: &Assessment) -> Vec<String> {
    let mut lines = to_look_at(pdf, assessment);
    if !lines.is_empty() {
        lines.insert(0, String::new());
    }
    lines
}

pub(super) fn file_name(pdf: &StatementPdf) -> String {
    quoted(&pdf.file.path().display().to_string())
}
