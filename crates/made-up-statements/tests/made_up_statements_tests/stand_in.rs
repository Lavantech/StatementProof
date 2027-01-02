use std::collections::BTreeMap;

use statementproof_application::{
    AssessmentRules, EvidenceMemory, MissingPostingDates, ProposalStore, ProposedTransaction,
    process_statements, record_reading, take_in_statements, unread_pages,
};
use statementproof_made_up_statements::{
    COMMON_CASES, Line, MadeUpStatement, Measurement, made_up_statements,
};
use statementproof_pdf_statements::PdfStatementReader;
use statementproof_workspace_store::WorkspaceStore;

use crate::one_file::OneFile;

const IS_THE_LAST_TRY: bool = true;

pub(crate) fn statement(name: &str) -> MadeUpStatement {
    made_up_statements(COMMON_CASES)
        .into_iter()
        .find(|statement| statement.name == name)
        .unwrap()
}

pub(crate) fn measure_with(
    statement: &MadeUpStatement,
    mistake: impl Fn(usize, &mut Vec<ProposedTransaction>),
) -> Measurement {
    let mut store = WorkspaceStore::in_memory().unwrap();
    let rules = AssessmentRules {
        missing_posting_dates: MissingPostingDates::BlockExport,
        proposals: &PdfStatementReader,
    };
    let file = OneFile {
        bytes: statement.pdf(),
    };
    let intake = take_in_statements(
        &file,
        &PdfStatementReader,
        &EvidenceMemory::default(),
        &BTreeMap::new(),
    )
    .unwrap();
    for unread in unread_pages(&intake.statements, &rules, &store).unwrap() {
        let mut answer = right_answer(&statement.pages[unread.page.number - 1]);
        mistake(unread.page.number, &mut answer);
        if record_reading(&unread, &answer, IS_THE_LAST_TRY, &mut store).is_err() {
            break;
        }
    }
    let review = process_statements(intake, &rules, &mut store).unwrap();
    let [item] = &review.items[..] else {
        panic!("there is one statement");
    };
    let reading = store.proposals(&item.pdf.fingerprint).unwrap();
    Measurement::of(statement, &reading, &item.assessment.result)
}

fn right_answer(lines: &[Line]) -> Vec<ProposedTransaction> {
    let lines = (1..).zip(lines);
    lines
        .filter_map(|(number, line)| right_transaction(number, line))
        .collect()
}

fn right_transaction(number: usize, line: &Line) -> Option<ProposedTransaction> {
    let Line::Entry(known) = line else {
        return None;
    };
    let date = |position: usize| known.dates.get(position).cloned();
    Some(ProposedTransaction {
        category: None,
        first_line: number,
        last_line: number + known.lines_below(),
        transaction_date: date(0),
        posting_date: date(1),
        description: known.description.clone(),
        amount: known.amount.clone(),
        kind: known.kind,
        foreign: known.foreign.clone(),
    })
}
