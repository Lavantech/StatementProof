use std::collections::BTreeSet;

use proptest::collection::vec;
use proptest::prelude::{any, prop_assert, prop_assert_eq, prop_assume};
use proptest::proptest;
use proptest::sample::Index;
use statementproof_application::ExportScope::Everything;
use statementproof_application::{ItemResult, ProposedTransaction, ReviewCause};

use super::ai_answers_tests::{right_answer, turned};
use crate::made_up_statement::{
    MadeUpStatement, exported_in, same_statements_every_time, statement,
};
use crate::processor::Processor;

fn right_answer_without_signs(made_up: &MadeUpStatement) -> Vec<ProposedTransaction> {
    let rows = right_answer(made_up).into_iter();
    rows.map(|row| ProposedTransaction {
        amount: row.amount.replace('-', ""),
        ..row
    })
    .collect()
}

fn process(made_up: &MadeUpStatement, answer: &[ProposedTransaction]) -> (ItemResult, Vec<String>) {
    let root = tempfile::tempdir().unwrap();
    let processor = Processor::in_folder(root.path());
    processor.add("may", &[&made_up.pdf_without_signs()]);
    let results = processor.process_with(&|_| answer.to_vec());
    let [result] = results.try_into().unwrap();
    processor.export(Everything);
    (result, processor.outbox())
}

fn asks_for_the_direction() -> ItemResult {
    let causes = BTreeSet::from([ReviewCause::DirectionUnproven]);
    ItemResult::NeedsReview(causes)
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn a_statement_without_signs_is_exported_to_the_cent_or_asked_about(made_up in statement(4)) {
        let answer = right_answer_without_signs(&made_up);

        let (result, outbox) = process(&made_up, &answer);

        if made_up.opening == made_up.closing() {
            prop_assert_eq!(result, asks_for_the_direction());
            prop_assert_eq!(outbox, Vec::<String>::new());
        } else {
            prop_assert!(matches!(result, ItemResult::New(_)), "{result:?}");
            prop_assert_eq!(exported_in(&outbox), made_up.expected());
        }
    }

    #[test]
    fn a_purchase_and_its_refund_are_asked_about(made_up in statement(4), bought in any::<Index>()) {
        let mut made_up = made_up;
        let mut refund = made_up.rows[bought.index(made_up.rows.len())].clone();
        refund.spent = -refund.spent;
        made_up.rows.push(refund);
        let answer = right_answer_without_signs(&made_up);

        let (result, outbox) = process(&made_up, &answer);

        prop_assert_eq!(result, asks_for_the_direction());
        prop_assert_eq!(outbox, Vec::<String>::new());
    }

    #[test]
    fn a_direction_that_ai_turned_around_is_never_exported(
        made_up in statement(4),
        is_turned in vec(any::<bool>(), 12),
    ) {
        let mut answer = right_answer_without_signs(&made_up);
        let rows = answer.iter_mut().zip(is_turned);
        let turned_rows: Vec<_> = rows.filter_map(|(row, is_turned)| is_turned.then_some(row)).collect();
        prop_assume!(!turned_rows.is_empty());
        for row in turned_rows {
            row.direction = turned(row.direction);
        }

        let (result, outbox) = process(&made_up, &answer);

        prop_assert!(matches!(result, ItemResult::NeedsReview(_)), "{result:?}");
        prop_assert_eq!(outbox, Vec::<String>::new());
    }
}
