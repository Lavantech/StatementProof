use statementproof_application::PostedTransaction;
use statementproof_domain::ForeignDetails;

use crate::foreign_note::{read_note, write_note};

const LONGEST_NAME: usize = 32;
const BETWEEN_NOTES: &str = " | ";
const BEFORE_THE_CATEGORY: &str = " | Category ";

#[derive(Default)]
pub(crate) struct Memo {
    pub(crate) full_name: Option<String>,
    pub(crate) category: Option<String>,
    pub(crate) foreign: ForeignDetails,
}

pub(crate) fn short_name(description: &str) -> String {
    let start: String = description.chars().take(LONGEST_NAME).collect();
    start.trim_end().to_owned()
}

pub(crate) fn write_memo(transaction: &PostedTransaction) -> Option<String> {
    let mut memo = String::new();
    if is_longer_than_a_name(&transaction.description) {
        memo.push_str(&transaction.description);
    }
    if let Some(category) = &transaction.category {
        memo.push_str(BEFORE_THE_CATEGORY);
        memo.push_str(category);
    }
    if let Some(note) = write_note(&transaction.foreign) {
        memo.push_str(BETWEEN_NOTES);
        memo.push_str(&note);
    }
    let memo = memo.strip_prefix(BETWEEN_NOTES).unwrap_or(&memo);
    (!memo.is_empty()).then(|| memo.to_owned())
}

pub(crate) fn read_memo(name: &str, memo: &str) -> Memo {
    let starts_with_the_full_name = is_longer_than_a_name(memo) && short_name(memo) == name;
    let memo = if starts_with_the_full_name {
        memo.to_owned()
    } else {
        format!("{BETWEEN_NOTES}{memo}")
    };
    let with_a_note = memo.rsplit_once(BETWEEN_NOTES);
    let (memo, foreign) = with_a_note
        .and_then(|(before, note)| Some((before, read_note(note)?)))
        .unwrap_or_else(|| (&memo, ForeignDetails::default()));
    let (full_name, category) = match memo.rsplit_once(BEFORE_THE_CATEGORY) {
        Some((before, category)) => (before, Some(category.to_owned())),
        None => (memo, None),
    };
    Memo {
        full_name: (!full_name.is_empty()).then(|| full_name.to_owned()),
        category,
        foreign,
    }
}

fn is_longer_than_a_name(text: &str) -> bool {
    text.chars().nth(LONGEST_NAME).is_some()
}
