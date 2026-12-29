use std::ops::ControlFlow;

use proptest::prelude::{any, prop_assert, prop_assert_eq, prop_assume};
use proptest::proptest;
use proptest::sample::Index;
use statementproof_application::ExportScope::Everything;
use statementproof_application::{
    AiProblem, AiReaders, AssessmentRules, ColumnMatch, ColumnMatcher, Direction, ItemOutcome,
    MissingPostingDates, PrintedPage, ProposedTransaction, TransactionProposer, run_job, start_job,
};
use statementproof_pdf_statements::PdfStatementReader;

use crate::made_up_statement::{
    MadeUpStatement, exported_in, printed, same_statements_every_time, statement,
};
use crate::processor::Processor;

struct Answer(Vec<ProposedTransaction>);

impl TransactionProposer for Answer {
    fn propose(&self, _: &PrintedPage) -> Result<Vec<ProposedTransaction>, AiProblem> {
        Ok(self.0.clone())
    }
}

impl ColumnMatcher for Answer {
    fn match_columns(&self, _: &[String]) -> Result<ColumnMatch, AiProblem> {
        Err(AiProblem::Unavailable)
    }
}

#[derive(Debug, Clone, Copy)]
enum Slip {
    AmountsSwapped,
    NamesSwapped,
    NamesSwappedOnAWideRange,
    PostingDatesSwapped,
    LinesSwapped,
    RowForgotten,
    RowTwice,
    PairInvented,
    DirectionTurned,
    PostingDateLeftOut,
}

const SLIPS: [Slip; 10] = [
    Slip::AmountsSwapped,
    Slip::NamesSwapped,
    Slip::NamesSwappedOnAWideRange,
    Slip::PostingDatesSwapped,
    Slip::LinesSwapped,
    Slip::RowForgotten,
    Slip::RowTwice,
    Slip::PairInvented,
    Slip::DirectionTurned,
    Slip::PostingDateLeftOut,
];

fn right_answer(made_up: &MadeUpStatement) -> Vec<ProposedTransaction> {
    let lines_above = made_up.pdf().lines().count() - made_up.rows.len();
    let rows = (lines_above + 1..).zip(&made_up.rows);
    rows.map(|(line, row)| ProposedTransaction {
        first_line: line,
        last_line: line,
        transaction_date: Some(made_up.printed_day(row.made)),
        posting_date: Some(made_up.printed_day(row.posted)),
        description: row.name.to_owned(),
        amount: printed(row.spent),
        direction: if row.spent < 0 {
            Direction::ReducesDebt
        } else {
            Direction::IncreasesDebt
        },
    })
    .collect()
}

fn slip_up(answer: &mut Vec<ProposedTransaction>, slip: Slip, first: Index, second: Index) {
    let (first, second) = (first.index(answer.len()), second.index(answer.len()));
    let other = answer[second].clone();
    match slip {
        Slip::AmountsSwapped => {
            (answer[second].amount, answer[second].direction) =
                (answer[first].amount.clone(), answer[first].direction);
            (answer[first].amount, answer[first].direction) = (other.amount, other.direction);
        }
        Slip::NamesSwapped | Slip::NamesSwappedOnAWideRange => {
            answer[second].description = answer[first].description.clone();
            answer[first].description = other.description;
            if matches!(slip, Slip::NamesSwappedOnAWideRange) {
                let (top, bottom) = (first.min(second), first.max(second));
                let (from, to) = (answer[top].first_line, answer[bottom].last_line);
                for row in [top, bottom] {
                    (answer[row].first_line, answer[row].last_line) = (from, to);
                }
            }
        }
        Slip::PostingDatesSwapped => {
            answer[second].posting_date = answer[first].posting_date.clone();
            answer[first].posting_date = other.posting_date;
        }
        Slip::LinesSwapped => {
            (answer[second].first_line, answer[second].last_line) =
                (answer[first].first_line, answer[first].last_line);
            (answer[first].first_line, answer[first].last_line) =
                (other.first_line, other.last_line);
        }
        Slip::RowForgotten => {
            answer.remove(first);
        }
        Slip::RowTwice => answer.push(other),
        Slip::PairInvented => {
            let turned = |direction| match direction {
                Direction::IncreasesDebt => Direction::ReducesDebt,
                Direction::ReducesDebt => Direction::IncreasesDebt,
            };
            let mut back = other.clone();
            back.amount = back.amount.replace('-', "");
            back.direction = turned(back.direction);
            answer.extend([other, back]);
        }
        Slip::DirectionTurned => {
            answer[first].direction = match answer[first].direction {
                Direction::IncreasesDebt => Direction::ReducesDebt,
                Direction::ReducesDebt => Direction::IncreasesDebt,
            };
        }
        Slip::PostingDateLeftOut => answer[first].posting_date = None,
    }
}

fn process(processor: &Processor, answer: &Answer) -> Vec<Option<ItemOutcome>> {
    let rules = AssessmentRules {
        missing_posting_dates: MissingPostingDates::BlockExport,
        proposals: &PdfStatementReader,
        ai: Some(AiReaders {
            pages: answer,
            columns: answer,
        }),
    };
    let intake = processor.take_in();
    let job = start_job(&intake, &mut processor.store()).unwrap();
    let mut go_on = |_| ControlFlow::Continue(());
    run_job(&job, &intake, &rules, &mut processor.store(), &mut go_on)
        .unwrap()
        .continue_value()
        .unwrap();
    processor.export(Everything);
    processor.outcomes()
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn a_right_answer_is_exported_to_the_cent(made_up in statement(4)) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add_pdf("may", &made_up.pdf());

        let outcomes = process(&processor, &Answer(right_answer(&made_up)));

        prop_assert!(matches!(outcomes[..], [Some(ItemOutcome::Recorded(_))]), "{outcomes:?}");
        let mut expected = made_up.expected();
        expected.iter_mut().for_each(|transaction| transaction.id.clear());
        expected.sort();
        prop_assert_eq!(exported_in(&processor.outbox()), expected);
    }

    #[test]
    fn an_answer_with_one_slip_is_never_exported(
        made_up in statement(4),
        slip in proptest::sample::select(&SLIPS[..]),
        first in any::<Index>(),
        second in any::<Index>(),
    ) {
        let right = right_answer(&made_up);
        let mut wrong = right.clone();
        slip_up(&mut wrong, slip, first, second);
        let same_rows = |answer: &[ProposedTransaction]| {
            let mut rows: Vec<String> = answer.iter().map(|row| format!("{:?}", contents(row))).collect();
            rows.sort();
            rows
        };
        prop_assume!(same_rows(&wrong) != same_rows(&right));
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add_pdf("may", &made_up.pdf());

        let outcomes = process(&processor, &Answer(wrong.clone()));

        let shown: Vec<_> = wrong.iter().map(contents).collect();
        prop_assert!(
            matches!(outcomes[..], [Some(ItemOutcome::NeedsReview(_))]),
            "{outcomes:?}\n{shown:?}\n{}",
            made_up.pdf()
        );
        prop_assert_eq!(processor.outbox(), Vec::<String>::new());
    }
}

fn contents(row: &ProposedTransaction) -> (usize, [Option<&str>; 2], &str, &str, Direction) {
    (
        row.first_line,
        [row.transaction_date.as_deref(), row.posting_date.as_deref()],
        &row.description,
        &row.amount,
        row.direction,
    )
}
