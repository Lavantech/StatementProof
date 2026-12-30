use proptest::prelude::{Strategy, any, prop_assert, prop_assert_eq};
use proptest::proptest;
use proptest::sample::{Index, select, subsequence};
use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::ItemOutcome;
use statementproof_pdf_drawing::draw_pages;

use crate::made_up_statement::{
    MadeUpStatement, exported_in, same_statements_every_time, statement,
};
use crate::processor::Processor;

#[derive(Debug, Clone, Copy)]
enum Mistake {
    Amount,
    Sign,
    RowMissing,
    RowTwice,
    OpeningBalance,
    ClosingBalance,
}

const MISTAKES: [Mistake; 6] = [
    Mistake::Amount,
    Mistake::Sign,
    Mistake::RowMissing,
    Mistake::RowTwice,
    Mistake::OpeningBalance,
    Mistake::ClosingBalance,
];

fn with_mistake(right: &MadeUpStatement, mistake: Mistake, place: Index) -> String {
    let place = place.index(right.rows.len());
    let mut wrong = right.clone();
    match mistake {
        Mistake::Amount => {
            wrong.rows[place].spent += if right.rows[place].spent == -1 { 2 } else { 1 }
        }
        Mistake::Sign => wrong.rows[place].spent *= -1,
        Mistake::RowMissing => drop(wrong.rows.remove(place)),
        Mistake::RowTwice => wrong.rows.push(right.rows[place].clone()),
        Mistake::OpeningBalance | Mistake::ClosingBalance => wrong.opening += 1,
    }
    let balances = |statement: &MadeUpStatement| {
        let pdf = statement.pdf();
        let printed: Vec<String> = pdf
            .lines()
            .nth(3)
            .unwrap()
            .split('|')
            .map(str::to_owned)
            .collect();
        [printed[0].clone(), printed[1].clone()]
    };
    let [opening, closing] = balances(right);
    let [wrong_opening, wrong_closing] = balances(&wrong);
    let printed = match mistake {
        Mistake::OpeningBalance => [&wrong_opening, &closing],
        Mistake::ClosingBalance => [&opening, &wrong_closing],
        _ => [&opening, &closing],
    };
    wrong.pdf().replace(
        &format!("{wrong_opening}|{wrong_closing}|"),
        &format!("{}|{}|", printed[0], printed[1]),
    )
}

fn three_months() -> impl Strategy<Value = [MadeUpStatement; 3]> {
    (statement(0), statement(1), statement(2))
        .prop_map(|(first, second, third)| [first, second, third])
}

fn is_recorded(outcome: &Option<ItemOutcome>) -> bool {
    matches!(outcome, Some(ItemOutcome::Recorded(_)))
}

fn waits(outcome: &Option<ItemOutcome>) -> bool {
    matches!(outcome, Some(ItemOutcome::NeedsReview(_)))
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn a_right_pdf_is_exported_to_the_cent(made_up in statement(4)) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &[&made_up.pdf()]);

        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        prop_assert!(outcomes.len() == 1 && is_recorded(&outcomes[0]), "{outcomes:?}");
        prop_assert_eq!(exported_in(&processor.outbox()), made_up.expected());
    }

    #[test]
    fn one_mistake_always_blocks_the_export(
        made_up in statement(4),
        mistake in select(&MISTAKES[..]),
        place in any::<Index>(),
    ) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        let pdf = with_mistake(&made_up, mistake, place);
        processor.add("may", &[&pdf]);

        let outcomes = processor.process();
        processor.export(Everything);

        prop_assert!(outcomes.len() == 1 && waits(&outcomes[0]), "{outcomes:?}\n{pdf}");
        prop_assert_eq!(processor.outbox(), Vec::<String>::new());
    }

    #[test]
    fn every_statement_is_exported_or_waits_for_the_owner(
        months in three_months(),
        right in subsequence(vec![0_usize, 1, 2], 0..=3),
        place in any::<Index>(),
    ) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        for (month, made_up) in months.iter().enumerate() {
            let pdf = if right.contains(&month) {
                made_up.pdf()
            } else {
                with_mistake(made_up, Mistake::RowMissing, place)
            };
            processor.add(&format!("statement-{month}"), &[&pdf]);
        }

        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        prop_assert_eq!(outcomes.len(), months.len());
        for (month, outcome) in outcomes.iter().enumerate() {
            let is_as_expected = if right.contains(&month) { is_recorded(outcome) } else { waits(outcome) };
            prop_assert!(is_as_expected, "{outcomes:?}");
        }
        let mut expected: Vec<_> = right.iter().flat_map(|&month| months[month].expected()).collect();
        expected.sort();
        prop_assert_eq!(exported_in(&processor.outbox()), expected);
    }

    #[test]
    fn a_file_that_cannot_be_read_never_holds_back_the_others(
        months in three_months(),
        ending in select(&["pdf", "PDF", "csv", "xlsx", "txt"][..]),
        kept in any::<Index>(),
        noise in proptest::collection::vec(any::<u8>(), 0..200),
    ) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        let [first, second, broken] = &months;
        processor.add("january", &[&first.pdf()]);
        processor.add("february", &[&second.pdf()]);
        let mut damaged = draw_pages(&[&broken.pdf()]);
        damaged.truncate(kept.index(damaged.len()));
        damaged.extend(noise);
        processor.write(&format!("broken.{ending}"), &damaged);

        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        let exported = exported_in(&processor.outbox());
        for transaction in first.expected().iter().chain(&second.expected()) {
            prop_assert!(exported.contains(transaction), "{outcomes:?}");
        }
        prop_assert_eq!(outcomes.len() + processor.take_in().other_files, 3);
        prop_assert!(outcomes.iter().all(|outcome| is_recorded(outcome) || waits(outcome)));
    }

    #[test]
    fn a_statement_downloaded_again_is_never_exported_twice(made_up in statement(4)) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &[&made_up.pdf()]);
        processor.process();
        processor.export(NewAndCorrected);
        let first = processor.outbox();

        processor.add("may (1)", &[&made_up.pdf(), "Page 2 of 2"]);
        let outcomes = processor.process();
        let exported = processor.export(NewAndCorrected);

        let is_unchanged = |outcome: &Option<ItemOutcome>| matches!(outcome, Some(ItemOutcome::Unchanged(_)));
        prop_assert!(outcomes.len() == 2 && outcomes.iter().all(is_unchanged), "{outcomes:?}");
        prop_assert_eq!(exported, []);
        prop_assert_eq!(processor.outbox(), first);
    }
}
