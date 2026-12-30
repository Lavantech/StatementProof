use std::collections::BTreeSet;

use proptest::collection::vec;
use proptest::prelude::{any, prop_assert, prop_assert_eq, prop_assume};
use proptest::proptest;
use proptest::sample::Index;
use statementproof_application::ExportScope::Everything;
use statementproof_application::{ItemOutcome, ProposedTransaction, ReviewCause};

use super::ai_answers_tests::{Answer, right_answer, turned};
use crate::made_up_statement::{
    MadeUpStatement, exported_in, same_statements_every_time, statement,
};
use crate::processor::Processor;

fn without_signs(made_up: &MadeUpStatement, answer: Vec<ProposedTransaction>) -> Answer {
    let rows = answer.into_iter().map(|row| ProposedTransaction {
        amount: row.amount.replace('-', ""),
        ..row
    });
    let answer = Answer(rows.collect());
    assert_eq!(made_up.rows.len(), answer.0.len());
    answer
}

fn process(made_up: &MadeUpStatement, answer: &Answer) -> (Option<ItemOutcome>, Vec<String>) {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add("may", &[&made_up.pdf_without_signs()]);
    let [outcome] = processor.process_with(answer).try_into().unwrap();
    processor.export(Everything);
    (outcome, processor.outbox())
}

fn asks_for_the_direction() -> Option<ItemOutcome> {
    let causes = BTreeSet::from([ReviewCause::DirectionUnproven]);
    Some(ItemOutcome::NeedsReview(causes))
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn a_statement_without_signs_is_exported_to_the_cent_or_asked_about(made_up in statement(4)) {
        let answer = without_signs(&made_up, right_answer(&made_up));

        let (outcome, outbox) = process(&made_up, &answer);

        if made_up.opening == made_up.closing() {
            prop_assert_eq!(outcome, asks_for_the_direction());
            prop_assert_eq!(outbox, Vec::<String>::new());
        } else {
            prop_assert!(matches!(outcome, Some(ItemOutcome::Recorded(_))), "{outcome:?}");
            prop_assert_eq!(exported_in(&outbox), made_up.expected());
        }
    }

    #[test]
    fn a_purchase_and_its_refund_are_asked_about(made_up in statement(4), bought in any::<Index>()) {
        let mut made_up = made_up;
        let mut refund = made_up.rows[bought.index(made_up.rows.len())].clone();
        refund.spent = -refund.spent;
        made_up.rows.push(refund);
        let answer = without_signs(&made_up, right_answer(&made_up));

        let (outcome, outbox) = process(&made_up, &answer);

        prop_assert_eq!(outcome, asks_for_the_direction());
        prop_assert_eq!(outbox, Vec::<String>::new());
    }

    #[test]
    fn a_direction_that_ai_turned_around_is_never_exported(
        made_up in statement(4),
        is_turned in vec(any::<bool>(), 12),
    ) {
        let mut answer = without_signs(&made_up, right_answer(&made_up));
        let rows = answer.0.iter_mut().zip(is_turned);
        let turned_rows: Vec<_> = rows.filter_map(|(row, is_turned)| is_turned.then_some(row)).collect();
        prop_assume!(!turned_rows.is_empty());
        for row in turned_rows {
            row.direction = turned(row.direction);
        }

        let (outcome, outbox) = process(&made_up, &answer);

        prop_assert!(matches!(outcome, Some(ItemOutcome::NeedsReview(_))), "{outcome:?}");
        prop_assert_eq!(outbox, Vec::<String>::new());
    }
}
