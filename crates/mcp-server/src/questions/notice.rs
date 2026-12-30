use statementproof_application::{
    RecordedStatement, ReviewCause, ReviewItem, StatementReview, find_gaps,
};

use super::form::{Form, plain};
use super::item_message::file_names;
use super::open_item::open_causes;
use super::statement_gaps::{describe, is_new};
use super::transactions::differences;
use super::wording::{explain, explain_refusal};

const NOTICE: &str = "notice";
const MOST_NAMED: usize = 20;
const UNUSABLE_FILES: &str = "StatementProof cannot use these files as they are, and no answer \
    can change that. Everything else is not held back.";
const GAPS: &str = "These statements do not follow each other. They are exported all the same.";

pub(crate) fn notice(
    review: &StatementReview,
    recorded: &[RecordedStatement],
    has_a_form: impl Fn(&ReviewItem) -> bool,
) -> Option<Form> {
    let gaps = find_gaps(recorded).into_iter().filter(is_new);
    let sections = [
        section(UNUSABLE_FILES, unusable_files(review, has_a_form)),
        section(GAPS, gaps.map(|gap| describe(&gap)).collect()),
    ];
    let sections: Vec<String> = sections.into_iter().flatten().collect();
    (!sections.is_empty()).then(|| Form {
        id: NOTICE.to_owned(),
        message: sections.join("\n\n"),
        questions: Vec::new(),
    })
}

fn section(introduction: &str, mut lines: Vec<String>) -> Option<String> {
    if lines.is_empty() {
        return None;
    }
    let left = lines.len().saturating_sub(MOST_NAMED);
    if left > 0 {
        lines.truncate(MOST_NAMED);
        lines.push(format!("and {left} more"));
    }
    Some(format!("{introduction}\n\n- {}", lines.join("\n- ")))
}

fn unusable_files(
    review: &StatementReview,
    has_a_form: impl Fn(&ReviewItem) -> bool,
) -> Vec<String> {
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
            let (names, reasons) = (file_names(&item.group), reasons.join(" "));
            (!reasons.is_empty()).then(|| format!("{names}: {reasons}{details}"))
        });
    let of_refused = review.left_out.refused.iter().map(|refused| {
        let name = plain(&refused.file.path().display().to_string());
        format!("{name}: {}", explain_refusal(refused.problem))
    });
    of_items.chain(of_refused).collect()
}
