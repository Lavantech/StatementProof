use maud::{Html, html};
use statementproof_application::{NeededColumn, ReviewItem, StatementField, UnknownColumns};
use strum::IntoEnumIterator;

use crate::decision_form::{DecisionForm, NOT_USED, column_input};

pub(super) fn column_table(
    columns: &UnknownColumns,
    item: &ReviewItem,
    typed: &DecisionForm,
) -> Html {
    let missing: Vec<&str> = columns.missing.iter().copied().map(name_needed).collect();
    let rows = columns
        .columns
        .iter()
        .enumerate()
        .map(|(position, column)| {
            let suggested = item.assessment.suggested_columns.get(position);
            let suggested = suggested
                .copied()
                .flatten()
                .map_or(NOT_USED, StatementField::code);
            let chosen = typed.chosen_for(position).unwrap_or(suggested);
            (position, column, chosen)
        });
    html! {
        h2 { "Columns of the CSV" }
        p { "StatementProof does not know which column holds " (missing.join(", ")) "." }
        p {
            "A choice that is already made is only a suggestion. \
            Compare each one with the example from the first row."
        }
        table {
            thead { tr { th { "Name in the file" } th { "Example" } th { "What it holds" } } }
            tbody {
                @for (position, column, chosen) in rows {
                    tr {
                        th scope="row" { (column.name) }
                        td { (column.example) }
                        td { (field_choice(position, &column.name, chosen)) }
                    }
                }
            }
        }
    }
}

fn field_choice(position: usize, name: &str, chosen: &str) -> Html {
    html! {
        select name=(column_input(position)) aria-label={ "What " (name) " holds" } {
            option value=(NOT_USED) selected[chosen == NOT_USED] { "Nothing StatementProof needs" }
            @for field in StatementField::iter() {
                option value=(field.code()) selected[chosen == field.code()] { (name_field(field)) }
            }
        }
    }
}

fn name_needed(column: NeededColumn) -> &'static str {
    match column {
        NeededColumn::Date => "the date",
        NeededColumn::Description => "the description",
        NeededColumn::Amount => "the amount",
        NeededColumn::Currency => "the currency",
    }
}

fn name_field(field: StatementField) -> &'static str {
    match field {
        StatementField::TransactionId => "Transaction ID of the bank",
        StatementField::TransactionDate => "Transaction date",
        StatementField::PostingDate => "Posting date",
        StatementField::Description => "Description",
        StatementField::Type => "Type of transaction",
        StatementField::Amount => "Amount",
        StatementField::Debit => "Debit, what you spent",
        StatementField::Credit => "Credit, what was paid back",
        StatementField::Currency => "Currency",
    }
}
