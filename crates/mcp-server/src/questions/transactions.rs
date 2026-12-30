use statementproof_application::{
    Assessment, ExportBlocker, Finding, ParsedStatement, PrintedDates, StatementEntry,
    StatementEvidence, StatementGroup,
};
use statementproof_domain::{Date, Transaction};

use super::form::plain;
use super::wording::amount;

const MOST_SHOWN: usize = 5;

pub(super) fn differences(group: &StatementGroup, assessment: &Assessment) -> Vec<String> {
    let evidence = evidence_in(group);
    let of_the_csv = statement_in(group).map(|statement| (statement, "CSV line"));
    let read_by_ai = assessment
        .proposed
        .as_ref()
        .map(|proposed| (proposed, "Read by AI, number"));
    let rows = of_the_csv.or(read_by_ai);
    let differences: Vec<String> = assessment
        .blockers
        .iter()
        .filter_map(|blocker| describe(*blocker, rows, evidence))
        .collect();
    if differences.is_empty() {
        return differences;
    }
    let left = differences.len().saturating_sub(MOST_SHOWN);
    let introduction = "Transactions to look at. A purchase is negative, and a line of the PDF \
        shows its amount as printed.";
    [introduction.to_owned()]
        .into_iter()
        .chain(differences.into_iter().take(MOST_SHOWN))
        .chain((left > 0).then(|| format!("- and {left} more")))
        .collect()
}

pub(super) fn as_written(group: &StatementGroup) -> Vec<String> {
    let rows = with_an_amount(group).map(|transaction| {
        let cents = transaction.source_amount().cents();
        line(None, date_of(transaction), transaction.description(), cents)
    });
    ["The file writes these transactions:".to_owned()]
        .into_iter()
        .chain(rows)
        .collect()
}

pub(super) fn as_read(group: &StatementGroup) -> Vec<String> {
    let rows = with_an_amount(group).map(|transaction| {
        let cents = transaction.customer_amount().cents();
        let meaning = if cents.is_negative() {
            "you owe more"
        } else {
            "you owe less"
        };
        let row = line(None, date_of(transaction), transaction.description(), cents);
        format!("{row}, {meaning}")
    });
    ["StatementProof reads the amounts like this:".to_owned()]
        .into_iter()
        .chain(rows)
        .collect()
}

pub(super) fn evidence_in(group: &StatementGroup) -> Option<&StatementEvidence> {
    let mut sources = group.sources.iter();
    sources.find_map(|source| source.content.evidence())
}

fn statement_in(group: &StatementGroup) -> Option<&ParsedStatement> {
    let mut sources = group.sources.iter();
    sources.find_map(|source| source.content.statement())
}

fn with_an_amount(group: &StatementGroup) -> impl Iterator<Item = &Transaction> {
    statement_in(group)
        .into_iter()
        .flat_map(|statement| &statement.rows)
        .filter_map(|row| row.outcome.as_ref().ok())
        .filter(|transaction| transaction.source_amount().cents() != 0)
        .take(MOST_SHOWN)
}

fn describe(
    blocker: ExportBlocker,
    rows: Option<(&ParsedStatement, &str)>,
    evidence: Option<&StatementEvidence>,
) -> Option<String> {
    match blocker {
        ExportBlocker::PostingDateMissing { line }
        | ExportBlocker::Disagreement(
            Finding::UnreadRow { line }
            | Finding::RowNotOnStatement { line }
            | Finding::CurrencyDiffers { line },
        ) => rows.map(|(statement, place)| describe_row(line, statement, place)),
        ExportBlocker::Disagreement(Finding::EntryNotInRows { page, line }) => {
            let mut entries = evidence?.entries.iter();
            let entry = entries.find(|entry| (entry.page, entry.line) == (page, line))?;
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

fn describe_row(number: u64, statement: &ParsedStatement, place: &str) -> String {
    let place = format!("{place} {number}");
    let transaction = statement
        .rows
        .iter()
        .find(|row| row.line == number)
        .and_then(|row| row.outcome.as_ref().ok());
    match transaction {
        Some(transaction) => line(
            Some(&place),
            date_of(transaction),
            transaction.description(),
            transaction.customer_amount().cents(),
        ),
        None => format!("- {place}: this row cannot be read"),
    }
}

fn describe_entry(entry: &StatementEntry) -> String {
    let date = match entry.dates {
        PrintedDates::Unclear => None,
        PrintedDates::One(date) | PrintedDates::Two(_, date) => Some(date),
    };
    let place = format!("PDF page {}", entry.page);
    line(
        Some(&place),
        date,
        "as printed on the statement",
        entry.printed_cents,
    )
}

fn date_of(transaction: &Transaction) -> Option<Date> {
    transaction
        .posting_date()
        .or(transaction.transaction_date())
}

fn line(place: Option<&str>, date: Option<Date>, description: &str, cents: i64) -> String {
    let place = place.map(|place| format!("{place}: ")).unwrap_or_default();
    let date = date.map(|date| format!("{date}, ")).unwrap_or_default();
    format!("- {place}{date}{}, {}", plain(description), amount(cents))
}
