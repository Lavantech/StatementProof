use std::collections::{BTreeMap, BTreeSet};

use maud::{Html, html};
use statementproof_application::{RecordedDetails, RecordedStatement};
use statementproof_domain::Category;

use super::layout::owner_page;
use super::wording::{amount, statement_name};

pub(crate) fn statement_page(
    workspace: &str,
    number: usize,
    statement: &RecordedStatement,
    names: &BTreeSet<Category>,
    chosen: &BTreeMap<usize, Category>,
) -> Html {
    let title = statement_name(&statement.revision.key);
    owner_page(
        &title,
        &html! {
            p { "Opening balance " (amount(statement.opening_balance.cents()))
                ", closing balance " (amount(statement.closing_balance.cents()))
                ". A purchase is negative." }
            @match &statement.details {
                None => p { "The transactions were forgotten after their export." },
                Some(details) => {
                    form method="post" action={ "/workspaces/" (workspace) "/statements/" (number) } {
                        input type="hidden" name="statement" value=(title);
                        input type="hidden" name="revision" value=(statement.revision.revision);
                        (show_transactions(details, names, chosen))
                        @if !names.is_empty() { button { "Save categories" } }
                    }
                }
            }
        },
    )
}

fn show_transactions(
    details: &RecordedDetails,
    names: &BTreeSet<Category>,
    chosen: &BTreeMap<usize, Category>,
) -> Html {
    let transactions = &details.statement.contents().transactions;
    html! {
        table {
            thead {
                tr {
                    th { "Posted" }
                    th { "Description" }
                    th.amount { "Amount" }
                    th { "Exported" }
                    @if !names.is_empty() { th { "Category" } }
                }
            }
            tbody {
                @for (position, transaction) in transactions.iter().enumerate() {
                    tr {
                        td { (transaction.posted) }
                        td { (transaction.description) }
                        td.amount { (amount(transaction.amount.cents())) }
                        td { @if details.not_exported.contains(&position) { "No" } @else { "Yes" } }
                        @if !names.is_empty() {
                            td { (choose_category(position, names, chosen.get(&position))) }
                        }
                    }
                }
            }
        }
    }
}

fn choose_category(position: usize, names: &BTreeSet<Category>, chosen: Option<&Category>) -> Html {
    html! {
        select name={ "category-" (position) } aria-label="Category" {
            option value="" { "Unknown" }
            @for name in names {
                option value=(name) selected[Some(name) == chosen] { (name) }
            }
        }
    }
}
