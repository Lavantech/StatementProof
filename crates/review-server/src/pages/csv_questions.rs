use statementproof_application::{MissingFact, ReviewItem, SourceContent, StatementProblem};

use super::facts::{Kind, Question};
use crate::decision_form::{
    DAY_FIRST, DecisionForm, MONTH_FIRST, PURCHASES_NEGATIVE, PURCHASES_POSITIVE,
};

const DATE_ORDERS: &[(&str, &str)] = &[
    (MONTH_FIRST, "Month first, as in 01/31/2026"),
    (DAY_FIRST, "Day first, as in 31/01/2026"),
];
const SOURCE_SIGNS: &[(&str, &str)] = &[
    (PURCHASES_POSITIVE, "A purchase is a positive number"),
    (PURCHASES_NEGATIVE, "A purchase is a negative number"),
];

pub(super) fn csv_questions<'a>(item: &ReviewItem, typed: &'a DecisionForm) -> Vec<Question<'a>> {
    let missing = item
        .group
        .sources
        .iter()
        .find_map(|source| match &source.content {
            SourceContent::Csv(Err(StatementProblem::NeedsConfirmation(missing))) => Some(missing),
            _ => None,
        });
    let question = |fact: &MissingFact| match fact {
        MissingFact::Columns => Question {
            name: "columns",
            label: "Names of the columns, in the order of the file",
            hint: "The file has no names. For example: Transaction Date, Description, Amount",
            kind: Kind::Text,
            typed: &typed.columns,
        },
        MissingFact::Currency => Question {
            name: "csv_currency",
            label: "Currency of the amounts",
            hint: "The file does not name it.",
            kind: Kind::Currency,
            typed: &typed.csv_currency,
        },
        MissingFact::DateOrder => Question {
            name: "date_order",
            label: "Order of day and month",
            hint: "Every date in the file could be read both ways.",
            kind: Kind::Choice(DATE_ORDERS),
            typed: &typed.date_order,
        },
        MissingFact::SourceSign => Question {
            name: "source_sign",
            label: "How the file writes a purchase",
            hint: "Look for a purchase you remember.",
            kind: Kind::Choice(SOURCE_SIGNS),
            typed: &typed.source_sign,
        },
    };
    missing.into_iter().flatten().map(question).collect()
}
