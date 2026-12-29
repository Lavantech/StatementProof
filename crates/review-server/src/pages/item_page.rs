use std::collections::BTreeSet;

use maud::{Html, html};
use statementproof_application::{
    Confirmation, ConfirmedStatement, ExportBlocker, Finding, ItemResult, ParsedStatement,
    PrintedDates, ReviewCause, ReviewItem, StatementEntry, StatementEvidence,
};
use statementproof_domain::{Date, ExtractionPlan};

use super::column_table::column_table;
use super::csv_questions::csv_questions;
use super::facts::{Fact, statement_facts};
use super::layout::owner_page;
use super::wording::{amount, confirm, explain};
use crate::decision_form::{DecisionForm, Unreadable, confirmation_input};
use crate::statement_routes::item_path;

const TRANSACTIONS_TO_COMPARE: usize = 5;

pub(crate) enum Notice {
    Unreadable(Unreadable),
    NothingDecided,
    StillBlocked {
        causes: BTreeSet<ReviewCause>,
        blockers: Vec<ExportBlocker>,
    },
}

struct Difference {
    place: String,
    date: Option<Date>,
    description: String,
    cents: Option<i64>,
}

pub(crate) fn item_page(
    workspace: &str,
    item: &ReviewItem,
    uses_ai: bool,
    typed: &DecisionForm,
    notice: Option<Notice>,
) -> Html {
    let no_causes = BTreeSet::new();
    let causes = match &item.assessment.result {
        ItemResult::NeedsReview(causes) => causes,
        ItemResult::New(_) | ItemResult::Unchanged(_) | ItemResult::Corrected(_) => &no_causes,
    };
    let evidence = find_evidence(item);
    let is_read_by_ai = item.assessment.proposed.is_some();
    let is_pdf_alone = item.group.plan == ExtractionPlan::PdfOnly;
    let is_checked = matches!(item.group.plan, ExtractionPlan::Csv { .. })
        || (is_pdf_alone && (is_read_by_ai || asks_for_facts(causes)));
    let facts = if is_checked {
        let confirmed = &item.next_decision.statement;
        let no_pdf = ConfirmedStatement::default().as_evidence();
        statement_facts(evidence.unwrap_or(&no_pdf), confirmed, typed)
    } else {
        Vec::new()
    };
    let questions = csv_questions(item, typed);
    let columns = item.group.unknown_columns();
    let (still_open, blockers) = match &notice {
        Some(Notice::StillBlocked { causes, blockers }) => (causes, blockers),
        _ => (causes, &item.assessment.blockers),
    };
    let confirmations = open_confirmations(&[causes, still_open]);
    let asks = columns.is_some()
        || !questions.is_empty()
        || !confirmations.is_empty()
        || (is_checked && asks_for_facts(causes));
    owner_page(
        &file_names(item),
        &html! {
            @if causes.is_empty() {
                p { "Nothing is open here. The statement is recorded the next time you process." }
            } @else {
                p {
                    "StatementProof records nothing from these files until this is resolved. "
                    "A version recorded before stays as it is. "
                    "Your other statements are not held back."
                }
                ul.causes { @for cause in causes { li { (explain(*cause)) } } }
            }
            @if let Some(notice) = &notice { (show_notice(notice)) }
            form method="post" action=(item_path(workspace, &item.next_decision.sources)) {
                input type="hidden" name="revision" value=(item.next_decision.revision);
                @if !facts.is_empty() { (show_facts(&facts, asks)) }
                @if let Some(columns) = columns { (column_table(columns, item, typed)) }
                @for question in &questions { (question.show()) }
                @for confirmation in &confirmations {
                    (ask_to_confirm(*confirmation, item, typed))
                }
                @if asks { button { "Check and save" } }
            }
            (show_differences(item, evidence, blockers))
            @if uses_ai && is_pdf_alone && !causes.is_empty() {
                (offer_another_reading(workspace, item, is_checked))
            }
            @if item.has_csv_answers && !causes.is_empty() {
                (offer_new_csv_answers(workspace, item))
            }
        },
    )
}

pub(super) fn file_names(item: &ReviewItem) -> String {
    let names: Vec<String> = item
        .group
        .sources
        .iter()
        .map(|source| source.file.path().display().to_string())
        .collect();
    names.join(" and ")
}

fn asks_for_facts(causes: &BTreeSet<ReviewCause>) -> bool {
    use ReviewCause::{
        AccountConflicting, AccountNotFound, BalanceDateConflicting, BalanceDateNotFound,
        ClosingBalanceConflicting, ClosingBalanceNotFound, CurrencyConflicting, CurrencyNotFound,
        OpeningBalanceConflicting, OpeningBalanceNotFound, PdfMissing, PeriodConflicting,
        PeriodNotFound,
    };
    causes.iter().any(|cause| {
        matches!(
            cause,
            AccountConflicting
                | AccountNotFound
                | BalanceDateConflicting
                | BalanceDateNotFound
                | ClosingBalanceConflicting
                | ClosingBalanceNotFound
                | CurrencyConflicting
                | CurrencyNotFound
                | OpeningBalanceConflicting
                | OpeningBalanceNotFound
                | PdfMissing
                | PeriodConflicting
                | PeriodNotFound
        )
    })
}

fn open_confirmations(causes: &[&BTreeSet<ReviewCause>]) -> Vec<Confirmation> {
    Confirmation::ALL
        .into_iter()
        .filter(|confirmation| {
            causes
                .iter()
                .any(|causes| causes.contains(&confirmation.resolves()))
        })
        .collect()
}

fn ask_to_confirm(confirmation: Confirmation, item: &ReviewItem, typed: &DecisionForm) -> Html {
    let statement = item
        .group
        .sources
        .iter()
        .find_map(|source| source.content.statement());
    html! {
        @if confirmation == Confirmation::Direction
            && let Some(statement) = statement
        {
            (show_signed_amounts(statement))
        }
        label {
            input type="checkbox" name=(confirmation_input(confirmation)) value="yes"
                checked[typed.confirms(confirmation)];
            " " (confirm(confirmation))
        }
    }
}

fn show_signed_amounts(statement: &ParsedStatement) -> Html {
    let transactions = statement
        .rows
        .iter()
        .filter_map(|row| row.outcome.as_ref().ok())
        .filter(|transaction| transaction.customer_amount().cents() != 0)
        .take(TRANSACTIONS_TO_COMPARE);
    html! {
        h2 { "How StatementProof reads the amounts" }
        table {
            thead { tr { th { "Description" } th { "Meaning" } th.amount { "Amount" } } }
            tbody {
                @for transaction in transactions {
                    @let cents = transaction.customer_amount().cents();
                    tr {
                        td { (transaction.description()) }
                        td { @if cents.is_negative() { "You owe more" } @else { "You owe less" } }
                        td.amount { (amount(cents)) }
                    }
                }
            }
        }
    }
}

fn offer_another_reading(workspace: &str, item: &ReviewItem, was_read: bool) -> Html {
    let item = item_path(workspace, &item.next_decision.sources);
    html! {
        form method="post" action={ (item) "/read-again" } {
            @if was_read {
                p { "If AI read something wrong, let it read the PDF again. Another model may read it better." }
            }
            button { @if was_read { "Read again with AI" } @else { "Read with AI" } }
        }
    }
}

fn offer_new_csv_answers(workspace: &str, item: &ReviewItem) -> Html {
    let item = item_path(workspace, &item.next_decision.sources);
    html! {
        form method="post" action={ (item) "/answer-again" } {
            p { "If an answer about the CSV was wrong, take your answers back and give new ones." }
            button { "Answer again" }
        }
    }
}

fn show_facts(facts: &[Fact<'_>], asks: bool) -> Html {
    html! {
        h2 { "Values of the statement" }
        table { tbody { @for fact in facts { (fact.show(asks)) } } }
    }
}

fn show_notice(notice: &Notice) -> Html {
    html! {
        div.notice role="alert" {
            @match notice {
                Notice::Unreadable(unreadable) => p { "Nothing was saved. " (unreadable.reason) },
                Notice::NothingDecided => p { "Nothing was saved, because you changed nothing." },
                Notice::StillBlocked { causes, .. } => {
                    p { "Nothing was saved. With these values:" }
                    ul { @for cause in causes { li { (explain(*cause)) } } }
                }
            }
        }
    }
}

fn show_differences(
    item: &ReviewItem,
    evidence: Option<&StatementEvidence>,
    blockers: &[ExportBlocker],
) -> Html {
    let statement = item
        .group
        .sources
        .iter()
        .find_map(|source| source.content.statement())
        .map(|statement| (Some(statement), "CSV line"));
    let proposed = item.assessment.proposed.as_ref();
    let rows = statement
        .or(proposed.map(|proposed| (Some(proposed), "Read by AI, number")))
        .unwrap_or((None, "CSV line"));
    let differences: Vec<Difference> = blockers
        .iter()
        .filter_map(|blocker| describe(*blocker, rows, evidence))
        .collect();
    html! {
        @if !differences.is_empty() {
            h2 { "Transactions to look at" }
            p { "A purchase is negative. A line from the PDF shows its amount as printed." }
            table {
                thead { tr { th { "Where" } th { "Date" } th { "Description" } th.amount { "Amount" } } }
                tbody {
                    @for difference in &differences {
                        tr {
                            td { (difference.place) }
                            td { @if let Some(date) = difference.date { (date) } }
                            td { (difference.description) }
                            td.amount { @if let Some(cents) = difference.cents { (amount(cents)) } }
                        }
                    }
                }
            }
        }
    }
}

fn describe(
    blocker: ExportBlocker,
    (statement, place): (Option<&ParsedStatement>, &str),
    evidence: Option<&StatementEvidence>,
) -> Option<Difference> {
    match blocker {
        ExportBlocker::PostingDateMissing { line }
        | ExportBlocker::Disagreement(
            Finding::UnreadRow { line }
            | Finding::RowNotOnStatement { line }
            | Finding::CurrencyDiffers { line },
        ) => Some(describe_row(line, statement, place)),
        ExportBlocker::Disagreement(Finding::EntryNotInRows { page, line }) => {
            let entry = evidence?
                .entries
                .iter()
                .find(|entry| (entry.page, entry.line) == (page, line))?;
            Some(describe_entry(entry))
        }
        ExportBlocker::CurrencyNotStated
        | ExportBlocker::Disagreement(
            Finding::NotFound(_)
            | Finding::Conflicting(_)
            | Finding::BalanceDateOutsidePeriod
            | Finding::BalanceChangeDiffers
            | Finding::NoRowInPeriod,
        ) => None,
    }
}

fn describe_row(line: u64, statement: Option<&ParsedStatement>, place: &str) -> Difference {
    let transaction = statement
        .into_iter()
        .flat_map(|statement| &statement.rows)
        .find(|row| row.line == line)
        .and_then(|row| row.outcome.as_ref().ok());
    Difference {
        place: format!("{place} {line}"),
        date: transaction.and_then(|row| row.posting_date().or(row.transaction_date())),
        description: transaction.map_or_else(
            || "This row cannot be read.".to_owned(),
            |row| row.description().to_owned(),
        ),
        cents: transaction.map(|row| row.customer_amount().cents()),
    }
}

fn describe_entry(entry: &StatementEntry) -> Difference {
    Difference {
        place: format!("PDF page {}", entry.page),
        date: match entry.dates {
            PrintedDates::Unclear => None,
            PrintedDates::One(date) | PrintedDates::Two(_, date) => Some(date),
        },
        description: "As printed on the statement".to_owned(),
        cents: Some(entry.printed_cents),
    }
}

fn find_evidence(item: &ReviewItem) -> Option<&StatementEvidence> {
    item.group
        .sources
        .iter()
        .find_map(|source| source.content.evidence())
}
