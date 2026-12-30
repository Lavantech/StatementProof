use std::fs;
use std::path::Path;

use proptest::prelude::{Strategy, any, prop_assert, prop_assert_eq, prop_assume};
use proptest::proptest;
use proptest::sample::{Index, subsequence};
use statementproof_application::ExportScope::{Everything, NewAndCorrected};
use statementproof_application::{ItemOutcome, OwnerDecisions, left_out};

use crate::made_up_statement::{
    Exported, MadeUpStatement, Row, csv_of, exported_in, same_statements_every_time, statement,
};
use crate::processor::Processor;
use statementproof_pdf_drawing::draw_pages;

#[derive(Debug, Clone, Copy)]
enum Mistake {
    AmountInCsv,
    SignInCsv,
    PurchaseDateInCsv,
    PostingDateInCsv,
    PurchaseDatesCalledPostingDatesInCsv,
    RowMissingInCsv,
    RowTwiceInCsv,
    RowMissingOnPdf,
    ClosingBalanceOnPdf,
}

const MISTAKES: [Mistake; 9] = [
    Mistake::AmountInCsv,
    Mistake::SignInCsv,
    Mistake::PurchaseDateInCsv,
    Mistake::PostingDateInCsv,
    Mistake::PurchaseDatesCalledPostingDatesInCsv,
    Mistake::RowMissingInCsv,
    Mistake::RowTwiceInCsv,
    Mistake::RowMissingOnPdf,
    Mistake::ClosingBalanceOnPdf,
];

fn with_mistake(right: &MadeUpStatement, mistake: Mistake, place: Index) -> (String, String) {
    let place = place.index(right.rows.len());
    let mut wrong = right.clone();
    match mistake {
        Mistake::AmountInCsv => wrong.rows[place].spent += 1,
        Mistake::SignInCsv => wrong.rows[place].spent *= -1,
        Mistake::PurchaseDateInCsv => {
            let made = &mut wrong.rows[place].made;
            *made = if *made == 1 { 2 } else { *made - 1 };
        }
        Mistake::PostingDateInCsv => {
            let posted = &mut wrong.rows[place].posted;
            *posted = if *posted == 28 { 27 } else { *posted + 1 };
        }
        Mistake::PurchaseDatesCalledPostingDatesInCsv => {
            for row in &mut wrong.rows {
                row.posted = row.made;
            }
        }
        Mistake::RowMissingInCsv | Mistake::RowMissingOnPdf => {
            wrong.rows.remove(place);
        }
        Mistake::RowTwiceInCsv => {
            let mut again = wrong.rows[place].clone();
            if !again.id.is_empty() {
                again.id.push_str("-again");
            }
            wrong.rows.push(again);
        }
        Mistake::ClosingBalanceOnPdf => wrong.opening += 1,
    }
    match mistake {
        Mistake::RowMissingOnPdf | Mistake::ClosingBalanceOnPdf => {
            let balance = |statement: &MadeUpStatement| {
                let pdf = statement.pdf();
                pdf.lines().nth(3).unwrap().to_owned()
            };
            let mut printed = balance(right);
            if matches!(mistake, Mistake::ClosingBalanceOnPdf) {
                let closing = |line: &str| line.split('|').nth(1).unwrap().to_owned();
                printed = printed.replace(&closing(&balance(right)), &closing(&balance(&wrong)));
            }
            (right.csv(), wrong.pdf().replace(&balance(&wrong), &printed))
        }
        Mistake::PurchaseDatesCalledPostingDatesInCsv => {
            let columns = |line: &str| {
                let mut columns: Vec<&str> = line.split(',').collect();
                columns.remove(1);
                columns.join(",") + "\n"
            };
            (wrong.csv().lines().map(columns).collect(), right.pdf())
        }
        _ => (wrong.csv(), right.pdf()),
    }
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn a_right_pair_is_exported_to_the_cent(made_up in statement(4)) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &made_up.csv(), &made_up.pdf());

        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        prop_assert!(matches!(outcomes[..], [Some(ItemOutcome::Recorded(_))]), "{outcomes:?}");
        prop_assert_eq!(exported_in(&processor.outbox()), made_up.expected());
    }

    #[test]
    fn a_french_csv_is_exported_to_the_cent(
        made_up in statement(4),
        space in proptest::sample::select(&[' ', '\u{a0}', '\u{202f}'][..]),
    ) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &made_up.french_csv(space), &made_up.pdf());

        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        prop_assert!(matches!(outcomes[..], [Some(ItemOutcome::Recorded(_))]), "{outcomes:?}");
        prop_assert_eq!(exported_in(&processor.outbox()), made_up.expected());
    }

    #[test]
    fn one_mistake_always_blocks_the_export(
        made_up in statement(4),
        mistake in proptest::sample::select(&MISTAKES[..]),
        place in any::<Index>(),
    ) {
        prop_assume!(
            !matches!(mistake, Mistake::PurchaseDatesCalledPostingDatesInCsv)
                || made_up.rows.iter().any(|row| row.made != row.posted)
        );
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        let (csv, pdf) = with_mistake(&made_up, mistake, place);
        processor.add("may", &csv, &pdf);

        let outcomes = processor.process();
        processor.export(Everything);

        let waits = |outcome: &Option<ItemOutcome>| matches!(outcome, Some(ItemOutcome::NeedsReview(_)));
        prop_assert!(!outcomes.is_empty() && outcomes.iter().all(waits), "{outcomes:?}\n{csv}\n{pdf}");
        prop_assert_eq!(processor.outbox(), Vec::<String>::new());
    }

    #[test]
    fn every_row_is_exported_or_reported_as_left_out(
        months in (statement(0), statement(1), statement(2)).prop_map(|(a, b, c)| [a, b, c]),
        with_pdf in subsequence(vec![0_usize, 1, 2], 1..=3),
    ) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        for month in &with_pdf {
            processor.add_pdf(&format!("statement-{month}"), &months[*month].pdf());
        }
        processor.add_csv("everything", &csv_of(&months));

        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        let recorded = |outcome: &Option<ItemOutcome>| matches!(outcome, Some(ItemOutcome::Recorded(_)));
        prop_assert!(outcomes.iter().all(recorded), "{outcomes:?}");
        let mut expected: Vec<_> = with_pdf.iter().flat_map(|&month| months[month].expected()).collect();
        expected.sort();
        prop_assert_eq!(exported_in(&processor.outbox()), expected);
        let reported = left_out(&processor.take_in(), &OwnerDecisions::default());
        let without_pdf = (0..3).filter(|month| !with_pdf.contains(month));
        let rows: usize = without_pdf.map(|month| months[month].rows.len()).sum();
        prop_assert_eq!(reported.rows.iter().map(|rows| rows.count).sum::<usize>(), rows);
    }

    #[test]
    fn a_file_that_cannot_be_read_never_holds_back_the_others(
        months in (statement(0), statement(1), statement(2)).prop_map(|(a, b, c)| [a, b, c]),
        ending in proptest::sample::select(&["csv", "pdf", "xlsx", "txt"][..]),
        kept in any::<Index>(),
        noise in proptest::collection::vec(any::<u8>(), 0..200),
    ) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        let [first, second, broken] = &months;
        processor.add("january", &first.csv(), &first.pdf());
        processor.add("february", &second.csv(), &second.pdf());
        let mut damaged = if ending == "pdf" {
            draw_pages(&[&broken.pdf()])
        } else {
            broken.csv().replace("Posting Date", "Column").into_bytes()
        };
        damaged.truncate(kept.index(damaged.len()));
        damaged.extend(noise);
        let folder = root.path().join("statements");
        fs::write(folder.join(format!("broken.{ending}")), damaged).unwrap();

        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        let exported = exported_in(&processor.outbox());
        for transaction in first.expected().iter().chain(&second.expected()) {
            prop_assert!(exported.contains(transaction), "{outcomes:?}");
        }
    }

    #[test]
    fn new_bank_ids_never_change_what_was_exported(
        made_up in statement(4),
        change in proptest::sample::select(&IdChange::ALL[..]),
    ) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &made_up.csv(), &made_up.pdf());
        processor.process();
        processor.export(NewAndCorrected);
        let first = exported_in(&processor.outbox());
        let mut later = made_up.clone();
        change.apply(&mut later.rows);
        processor.add_csv("may", &later.csv());
        empty(&root.path().join("outbox"));

        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        let is_new = |transaction: &Exported| !first.contains(transaction);
        prop_assert!(exported_in(&processor.outbox()).iter().all(is_new), "{outcomes:?}");
        empty(&root.path().join("outbox"));
        processor.export(Everything);
        let everything = exported_in(&processor.outbox());
        prop_assert_eq!(without_ids(&everything), without_ids(&first));
        let had_an_id = first.iter().filter(|transaction| !transaction.id.is_empty());
        prop_assert!(had_an_id.clone().all(|transaction| everything.contains(transaction)));
    }
}

fn empty(folder: &Path) {
    for file in fs::read_dir(folder).unwrap() {
        fs::remove_file(file.unwrap().path()).unwrap();
    }
}

fn without_ids(exported: &[Exported]) -> Vec<Exported> {
    let mut exported = exported.to_vec();
    for transaction in &mut exported {
        transaction.id.clear();
    }
    exported.sort();
    exported
}

#[derive(Debug, Clone, Copy)]
enum IdChange {
    Same,
    Removed,
    Renamed,
    MovedByOne,
    Reversed,
}

impl IdChange {
    const ALL: [Self; 5] = [
        Self::Same,
        Self::Removed,
        Self::Renamed,
        Self::MovedByOne,
        Self::Reversed,
    ];

    fn apply(self, rows: &mut [Row]) {
        let mut ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
        match self {
            Self::Same => {}
            Self::Removed => ids.iter_mut().for_each(String::clear),
            Self::Renamed => ids.iter_mut().for_each(|id| id.insert_str(0, "new-")),
            Self::MovedByOne => ids.rotate_left(1),
            Self::Reversed => ids.reverse(),
        }
        for (row, id) in rows.iter_mut().zip(ids) {
            row.id = id;
        }
    }
}
