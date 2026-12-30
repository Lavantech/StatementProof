use statementproof_application::{
    MissingFact, SourceContent, StatementField, StatementProblem, UnknownColumns,
};
use strum::IntoEnumIterator;

use super::form::{Choice, Kind, Question, currencies};
use super::open_item::OpenItem;
use super::question_names::{
    COLUMN_NAMES, CSV_CURRENCY, DATE_ORDER, DAY_FIRST, MONTH_FIRST, NOT_USED, column_question,
};
use super::shown_text::quoted;
use super::wording::name_field;

impl OpenItem<'_> {
    pub(super) fn about_the_csv(&self) -> Vec<Question> {
        if let Some(unknown) = self.item.group.unknown_columns() {
            return self.about_columns(unknown);
        }
        let is_missing = |fact| {
            let mut contents = self
                .groups()
                .flat_map(|group| &group.sources)
                .map(|source| &source.content);
            contents.any(|content| match content {
                SourceContent::Csv(Err(StatementProblem::NeedsConfirmation(missing))) => {
                    missing.contains(&fact)
                }
                _ => false,
            })
        };
        [
            (
                MissingFact::Columns,
                Question::new(
                    COLUMN_NAMES,
                    "Names of the columns, in the order of the file",
                    Kind::Text,
                )
                .with_hint(
                    "The file has no names. For example: Transaction Date, Description, Amount",
                ),
            ),
            (
                MissingFact::Currency,
                Question::new(CSV_CURRENCY, "Currency of the amounts", currencies())
                    .with_hint("The CSV does not name it."),
            ),
            (
                MissingFact::DateOrder,
                Question::new(
                    DATE_ORDER,
                    "Order of day and month",
                    Kind::Choice(vec![
                        Choice::new(MONTH_FIRST, "Month first, as in 01/31/2026"),
                        Choice::new(DAY_FIRST, "Day first, as in 31/01/2026"),
                    ]),
                )
                .with_hint("Every date in the CSV could be read both ways."),
            ),
        ]
        .into_iter()
        .filter(|(fact, question)| is_missing(*fact) || self.typed.has(&question.name))
        .map(|(_, question)| question)
        .collect()
    }

    fn about_columns(&self, unknown: &UnknownColumns) -> Vec<Question> {
        let unused = Choice::new(NOT_USED, "Nothing StatementProof needs");
        let fields =
            StatementField::iter().map(|field| Choice::new(field.code(), name_field(field)));
        let choices: Vec<Choice> = [unused].into_iter().chain(fields).collect();
        let suggested = &self.item.assessment.suggested_columns;
        unknown
            .columns
            .iter()
            .enumerate()
            .map(|(position, column)| {
                let suggested = suggested.get(position).copied().flatten();
                let label = format!("What the column {} holds", quoted(&column.name));
                let question = Question::new(
                    column_question(position),
                    label,
                    Kind::Choice(choices.clone()),
                );
                let question = if self.showing.shows_transactions {
                    question.with_hint(format!("For example: {}", quoted(&column.example)))
                } else {
                    question
                };
                Question {
                    suggested: suggested.map_or(NOT_USED, StatementField::code).to_owned(),
                    ..question
                }
            })
            .collect()
    }
}
