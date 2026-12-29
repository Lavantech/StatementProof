use std::collections::BTreeSet;

use maud::{Html, html};
use syncengine_application::{
    ConfirmedStatement, ExportBlocker, Finding, ItemResult, MissingFact, ParsedStatement,
    PrintedDates, ReviewCause, ReviewItem, SourceContent, StatementEntry, StatementEvidence,
    StatementProblem,
};
use syncengine_domain::{Date, ExtractionPlan};

use super::facts::{Fact, Kind, Question, statement_facts};
use super::layout::owner_page;
use super::wording::{amount, explain};
use crate::decision_form::{
    DAY_FIRST, DecisionForm, MONTH_FIRST, PURCHASES_NEGATIVE, PURCHASES_POSITIVE, Unreadable,
};
use crate::statement_routes::item_path;

const DATE_ORDERS: &[(&str, &str)] = &[
    (MONTH_FIRST, "Month first, as in 01/31/2026"),
    (DAY_FIRST, "Day first, as in 31/01/2026"),
];
const SOURCE_SIGNS: &[(&str, &str)] = &[
    (PURCHASES_POSITIVE, "A purchase is a positive number"),
    (PURCHASES_NEGATIVE, "A purchase is a negative number"),
];

pub(crate) enum Notice {
    Unreadable(Unreadable),
    NothingDecided,
    StillBlocked(BTreeSet<ReviewCause>),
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
    let asks = !questions.is_empty() || (is_checked && asks_for_facts(causes));
    owner_page(
        &file_names(item),
        &html! {
            @if causes.is_empty() {
                p { "Nothing is open here. The statement is recorded the next time you process." }
            } @else {
                p { "This statement is not exported until this is resolved. Your other statements are not held back." }
                ul.causes { @for cause in causes { li { (explain(*cause)) } } }
            }
            @if let Some(notice) = notice { (show_notice(&notice)) }
            form method="post" action=(item_path(workspace, &item.next_decision.sources)) {
                input type="hidden" name="revision" value=(item.next_decision.revision);
                @if !facts.is_empty() { (show_facts(&facts, asks)) }
                @for question in &questions { (question.show()) }
                @if asks { button { "Check and save" } }
            }
            (show_differences(item, evidence))
            @if uses_ai && is_pdf_alone && !causes.is_empty() {
                (offer_another_reading(workspace, item, is_checked))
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

fn show_facts(facts: &[Fact<'_>], asks: bool) -> Html {
    html! {
        h2 { "Values of the statement" }
        table { tbody { @for fact in facts { (fact.show(asks)) } } }
    }
}

fn csv_questions<'a>(item: &ReviewItem, typed: &'a DecisionForm) -> Vec<Question<'a>> {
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

fn show_notice(notice: &Notice) -> Html {
    html! {
        div.notice role="alert" {
            @match notice {
                Notice::Unreadable(unreadable) => p { "Nothing was saved. " (unreadable.reason) },
                Notice::NothingDecided => p { "Nothing was saved, because you changed nothing." },
                Notice::StillBlocked(causes) => {
                    p { "Nothing was saved. With these values:" }
                    ul { @for cause in causes { li { (explain(*cause)) } } }
                }
            }
        }
    }
}

fn show_differences(item: &ReviewItem, evidence: Option<&StatementEvidence>) -> Html {
    let statement = item
        .group
        .sources
        .iter()
        .find_map(|source| source.content.statement())
        .map(|statement| (statement, "CSV line"));
    let proposed = item.assessment.proposed.as_ref();
    let rows = statement.or(proposed.map(|proposed| (proposed, "Read by AI, number")));
    let differences: Vec<Difference> = item
        .assessment
        .blockers
        .iter()
        .filter_map(|blocker| describe(*blocker, rows, evidence))
        .collect();
    html! {
        @if !differences.is_empty() {
            h2 { "Transactions to look at" }
            p { "A purchase is negative." }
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
    rows: Option<(&ParsedStatement, &str)>,
    evidence: Option<&StatementEvidence>,
) -> Option<Difference> {
    match blocker {
        ExportBlocker::PostingDateMissing { line }
        | ExportBlocker::Disagreement(
            Finding::UnreadRow { line }
            | Finding::RowNotOnStatement { line }
            | Finding::CurrencyDiffers { line },
        ) => {
            let (statement, place) = rows?;
            Some(describe_row(line, statement, place))
        }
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
            | Finding::BalanceChangeDiffers,
        ) => None,
    }
}

fn describe_row(line: u64, statement: &ParsedStatement, place: &str) -> Difference {
    let transaction = statement
        .rows
        .iter()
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
        cents: entry.printed_cents.checked_neg(),
    }
}

fn find_evidence(item: &ReviewItem) -> Option<&StatementEvidence> {
    item.group
        .sources
        .iter()
        .find_map(|source| source.content.evidence())
}
