use statementproof_application::PostedTransaction;
use statementproof_domain::{ForeignDetails, TransactionKind};

use crate::foreign_note::{read_note, write_note};
use crate::type_names::{kind_named, name_of};

const LONGEST_NAME: usize = 32;
const LONGEST_MEMO: usize = 255;
const BETWEEN_NOTES: &str = " | ";
const BEFORE_THE_CATEGORY: &str = " | Category ";

#[derive(Default)]
pub(crate) struct Memo {
    pub(crate) full_name: Option<String>,
    pub(crate) kind: Option<TransactionKind>,
    pub(crate) category: Option<String>,
    pub(crate) foreign: ForeignDetails,
}

pub(crate) fn short_name(description: &str) -> String {
    let start: String = description.chars().take(LONGEST_NAME).collect();
    start.trim_end().to_owned()
}

pub(crate) fn write_memo(transaction: &PostedTransaction) -> String {
    let mut memo = String::new();
    if is_longer_than_a_name(&transaction.description) {
        memo.push_str(&transaction.description);
    }
    if let Some(kind) = transaction.kind {
        memo.push_str(BETWEEN_NOTES);
        memo.push_str(name_of(kind));
    }
    if let Some(category) = &transaction.category {
        memo.push_str(BEFORE_THE_CATEGORY);
        memo.push_str(category);
    }
    if let Some(note) = write_note(&transaction.foreign) {
        memo.push_str(BETWEEN_NOTES);
        memo.push_str(&note);
    }
    memo.strip_prefix(BETWEEN_NOTES).unwrap_or(&memo).to_owned()
}

pub(crate) fn is_too_long(memo: &str) -> bool {
    memo.chars().count() > LONGEST_MEMO
}

pub(crate) fn read_memo(name: &str, memo: &str) -> Memo {
    let starts_with_the_full_name = is_longer_than_a_name(memo) && short_name(memo) == name;
    let memo = if starts_with_the_full_name {
        memo.to_owned()
    } else {
        format!("{BETWEEN_NOTES}{memo}")
    };
    let (memo, foreign) = split_last_note(&memo, read_note);
    let (memo, category) = match memo.rsplit_once(BEFORE_THE_CATEGORY) {
        Some((before, category)) => (before, Some(category.to_owned())),
        None => (memo, None),
    };
    let (full_name, kind) = split_last_note(memo, kind_named);
    Memo {
        full_name: (!full_name.is_empty()).then(|| full_name.to_owned()),
        kind,
        category,
        foreign: foreign.unwrap_or_default(),
    }
}

fn split_last_note<T>(memo: &str, read: fn(&str) -> Option<T>) -> (&str, Option<T>) {
    memo.rsplit_once(BETWEEN_NOTES)
        .and_then(|(before, note)| Some((before, Some(read(note)?))))
        .unwrap_or((memo, None))
}

fn is_longer_than_a_name(text: &str) -> bool {
    text.chars().nth(LONGEST_NAME).is_some()
}
