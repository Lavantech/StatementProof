use statementproof_application::{ReviewCause, ReviewItem, StatementReview};

use super::form::{Form, plain};
use super::item_message::file_names;
use super::open_item::open_causes;
use super::transactions::differences;
use super::wording::{explain, explain_refusal};

const NOTICE: &str = "notice";
const MOST_NAMED: usize = 20;

pub(crate) fn notice(
    review: &StatementReview,
    has_a_form: impl Fn(&ReviewItem) -> bool,
) -> Option<Form> {
    let is_a_question_open = review.items.iter().any(&has_a_form);
    let is_worth_a_notice = |cause: &ReviewCause| match cause {
        ReviewCause::CsvPossiblyNotRead => !is_a_question_open,
        ReviewCause::DetailsForgotten => false,
        cause => !cause.waits_for_ai(),
    };
    let of_items = review
        .items
        .iter()
        .filter(|item| !has_a_form(item))
        .filter_map(|item| {
            let reasons: Vec<&str> = open_causes(item)
                .into_iter()
                .filter(is_worth_a_notice)
                .map(explain)
                .collect();
            let transactions = differences(&item.group, &item.assessment);
            let details: String = transactions
                .iter()
                .map(|line| format!("\n  {line}"))
                .collect();
            (!reasons.is_empty()).then(|| {
                (
                    file_names(&item.group),
                    reasons.join(" ") + details.as_str(),
                )
            })
        });
    let of_refused = review.left_out.refused.iter().map(|refused| {
        let name = plain(&refused.file.path().display().to_string());
        (name, explain_refusal(refused.problem).to_owned())
    });
    let mut lines: Vec<String> = of_items
        .chain(of_refused)
        .map(|(name, reason)| format!("- {name}: {reason}"))
        .collect();
    let left = lines.len().saturating_sub(MOST_NAMED);
    if left > 0 {
        lines.truncate(MOST_NAMED);
        lines.push(format!("- and {left} more"));
    }
    (!lines.is_empty()).then(|| Form {
        id: NOTICE.to_owned(),
        message: format!(
            "StatementProof cannot use these files as they are, and no answer can change that. \
            Everything else is not held back.\n\n{}",
            lines.join("\n")
        ),
        questions: Vec::new(),
    })
}
