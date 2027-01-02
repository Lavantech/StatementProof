use statementproof_application::{
    Assessment, Finding, PrintedDates, ProposedRow, StatementEntry, StatementPdf,
};
use statementproof_domain::{Date, Transaction};

use super::shown_text::{first_of, quoted};
use super::wording::amount;

const MOST_DIFFERENCES: usize = 5;
const MOST_DIRECTIONS: usize = 40;
const DIFFERENCES: &str = "Transactions to look at. A purchase is negative, and a line of the PDF \
    shows its amount as printed.";
const ON_THE_SCAN: &str = "Transactions on the scan. A purchase is negative:";
const DIRECTIONS: &str = "AI reads these amounts like this:";

pub(super) fn to_look_at(pdf: &StatementPdf, assessment: &Assessment) -> Vec<String> {
    let describe = |describe_one: &dyn Fn(Finding) -> Option<String>| -> Vec<String> {
        let findings = assessment.findings.iter().copied();
        findings.filter_map(describe_one).collect()
    };
    let differences = describe(&|finding| difference(finding, pdf, assessment));
    let directions = describe(&|finding| direction(finding, assessment));
    let mut lines = section(DIFFERENCES, differences, MOST_DIFFERENCES);
    lines.extend(section(DIRECTIONS, directions, MOST_DIRECTIONS));
    if assessment.findings.contains(&Finding::ScanNotConfirmed) {
        let all = assessment.proposed.iter().filter_map(read_from_the_scan);
        lines.extend(section(ON_THE_SCAN, all.collect(), usize::MAX));
    }
    lines
}

fn section(introduction: &str, lines: Vec<String>, most: usize) -> Vec<String> {
    if lines.is_empty() {
        return lines;
    }
    let shown = first_of(lines, most).into_iter();
    [introduction.to_owned()]
        .into_iter()
        .chain(shown.map(|line| format!("- {line}")))
        .collect()
}

fn difference(finding: Finding, pdf: &StatementPdf, assessment: &Assessment) -> Option<String> {
    match finding {
        Finding::PostingDateMissing { row }
        | Finding::RowUnread { row }
        | Finding::RowNotOnPdf { row } => Some(describe_row(row, &assessment.proposed)),
        Finding::EntryNotRead { page, line } => {
            let mut entries = pdf.evidence.as_ref().ok()?.entries.iter();
            let entry = entries.find(|entry| (entry.page, entry.line) == (page, line))?;
            Some(describe_entry(entry))
        }
        Finding::DirectionUnproven { .. }
        | Finding::ScanNotConfirmed
        | Finding::NotFound(_)
        | Finding::Conflicting(_)
        | Finding::BalanceDateOutsidePeriod
        | Finding::BalanceChangeDiffers => None,
    }
}

fn direction(finding: Finding, assessment: &Assessment) -> Option<String> {
    let Finding::DirectionUnproven { row } = finding else {
        return None;
    };
    let transaction = transaction_of(row, &assessment.proposed)?;
    let cents = transaction.amount.cents();
    let meaning = if cents.is_negative() {
        "you owe more"
    } else {
        "you owe less"
    };
    Some(describe_transaction(
        transaction,
        &format!("{}, {meaning}", amount(cents)),
    ))
}

fn read_from_the_scan(row: &ProposedRow) -> Option<String> {
    let transaction = row.outcome.as_ref().ok()?;
    let read = amount(transaction.amount.cents());
    Some(describe_transaction(transaction, &read))
}

fn describe_row(number: usize, proposed: &[ProposedRow]) -> String {
    let place = format!("Read by AI, number {number}");
    match transaction_of(number, proposed) {
        Some(transaction) => {
            let read = amount(transaction.amount.cents());
            format!("{place}: {}", describe_transaction(transaction, &read))
        }
        None => format!("{place}: the date or the amount is not clear"),
    }
}

fn transaction_of(number: usize, proposed: &[ProposedRow]) -> Option<&Transaction> {
    let row = proposed.iter().find(|row| row.number == number)?;
    row.outcome.as_ref().ok()
}

fn describe_entry(entry: &StatementEntry) -> String {
    let date = match entry.dates {
        PrintedDates::Unclear => None,
        PrintedDates::One(date) | PrintedDates::Two(_, date) => Some(date),
    };
    format!(
        "PDF page {}: {}{}, as printed on the statement",
        entry.page,
        before_the_amount(date),
        amount(entry.printed_cents)
    )
}

fn describe_transaction(transaction: &Transaction, amount: &str) -> String {
    let date = transaction
        .posting_date()
        .or(transaction.transaction_date());
    let description = quoted(&transaction.description);
    format!("{}{amount}, {description}", before_the_amount(date))
}

fn before_the_amount(date: Option<Date>) -> String {
    date.map(|date| format!("{date}, ")).unwrap_or_default()
}
