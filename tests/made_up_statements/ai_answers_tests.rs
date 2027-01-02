use proptest::prelude::{any, prop_assert, prop_assert_eq, prop_assume};
use proptest::proptest;
use proptest::sample::Index;
use statementproof_application::ExportScope::Everything;
use statementproof_application::{ItemResult, ProposedTransaction};
use statementproof_domain::{ForeignDetails, TransactionKind};

use crate::made_up_statement::{
    MadeUpStatement, Row, exported_in, printed, same_statements_every_time, statement,
};
use crate::processor::Processor;

#[derive(Debug, Clone, Copy)]
enum Slip {
    AmountsSwapped,
    NamesSwapped,
    NamesSwappedOnAWideRange,
    NameCutShort,
    PostingDatesSwapped,
    LinesSwapped,
    RowForgotten,
    RowTwice,
    PairInvented,
    DirectionTurned,
    PostingDateLeftOut,
}

const SLIPS: [Slip; 11] = [
    Slip::AmountsSwapped,
    Slip::NamesSwapped,
    Slip::NamesSwappedOnAWideRange,
    Slip::NameCutShort,
    Slip::PostingDatesSwapped,
    Slip::LinesSwapped,
    Slip::RowForgotten,
    Slip::RowTwice,
    Slip::PairInvented,
    Slip::DirectionTurned,
    Slip::PostingDateLeftOut,
];

pub(crate) fn right_answer(made_up: &MadeUpStatement) -> Vec<ProposedTransaction> {
    let lines_above = made_up.pdf().lines().count() - made_up.rows.len();
    let rows = (lines_above + 1..).zip(&made_up.rows);
    rows.map(|(line, row)| ProposedTransaction {
        category: None,
        first_line: line,
        last_line: line,
        transaction_date: Some(made_up.printed_day(row.made)),
        posting_date: Some(made_up.printed_day(row.posted)),
        description: row.name.to_owned(),
        amount: printed(row.spent),
        kind: if row.spent < 0 {
            TransactionKind::Payment
        } else {
            TransactionKind::Purchase
        },
        foreign: ForeignDetails::default(),
    })
    .collect()
}

pub(crate) fn turned(kind: TransactionKind) -> TransactionKind {
    if kind.increases_debt() {
        TransactionKind::Payment
    } else {
        TransactionKind::Purchase
    }
}

fn slip_up(answer: &mut Vec<ProposedTransaction>, slip: Slip, first: Index, second: Index) {
    let (first, second) = (first.index(answer.len()), second.index(answer.len()));
    let other = answer[second].clone();
    match slip {
        Slip::AmountsSwapped => {
            (answer[second].amount, answer[second].kind) =
                (answer[first].amount.clone(), answer[first].kind);
            (answer[first].amount, answer[first].kind) = (other.amount, other.kind);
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
        Slip::NameCutShort => {
            if let Some((name, _)) = other.description.rsplit_once(' ') {
                answer[second].description = name.to_owned();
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
            let mut back = other.clone();
            back.amount = back.amount.replace('-', "");
            back.kind = turned(back.kind);
            answer.extend([other, back]);
        }
        Slip::DirectionTurned => {
            answer[first].kind = turned(answer[first].kind);
        }
        Slip::PostingDateLeftOut => answer[first].posting_date = None,
    }
}

fn process(processor: &Processor, answer: &[ProposedTransaction]) -> Vec<ItemResult> {
    let results = processor.process_with(&|_| answer.to_vec());
    processor.export(Everything);
    results
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn a_right_answer_is_exported_to_the_cent(made_up in statement(4)) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &[&made_up.pdf()]);

        let results = process(&processor, &right_answer(&made_up));

        prop_assert!(matches!(results[..], [ItemResult::New(_)]), "{results:?}");
        prop_assert_eq!(exported_in(&processor.outbox()), made_up.expected());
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
        processor.add("may", &[&made_up.pdf()]);

        let results = process(&processor, &wrong);

        let shown: Vec<_> = wrong.iter().map(contents).collect();
        prop_assert!(
            matches!(results[..], [ItemResult::NeedsReview(_)]),
            "{results:?}\n{shown:?}\n{}",
            made_up.pdf()
        );
        prop_assert_eq!(processor.outbox(), Vec::<String>::new());
    }

    #[test]
    fn a_purchase_and_its_refund_are_never_forgotten_together(
        made_up in statement(4),
        bought in any::<Index>(),
    ) {
        let mut made_up = made_up;
        let without_both = made_up.rows.len() - 1;
        let bought = made_up.rows.remove(bought.index(made_up.rows.len()));
        let refund = Row { spent: -bought.spent, ..bought.clone() };
        made_up.rows.extend([bought, refund]);
        let mut answer = right_answer(&made_up);
        answer.truncate(without_both);
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &[&made_up.pdf()]);

        let results = process(&processor, &answer);

        prop_assert!(matches!(results[..], [ItemResult::NeedsReview(_)]), "{results:?}\n{}", made_up.pdf());
        prop_assert_eq!(processor.outbox(), Vec::<String>::new());
    }
}

fn contents(row: &ProposedTransaction) -> (usize, [Option<&str>; 2], &str, &str, TransactionKind) {
    (
        row.first_line,
        [row.transaction_date.as_deref(), row.posting_date.as_deref()],
        &row.description,
        &row.amount,
        row.kind,
    )
}
