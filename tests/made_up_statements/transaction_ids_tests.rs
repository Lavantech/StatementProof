use std::collections::BTreeSet;

use proptest::prelude::{Strategy, any, prop_assert, prop_assert_eq};
use proptest::proptest;
use proptest::sample::Index;
use statementproof_application::ExportScope::NewAndCorrected;
use statementproof_application::{ItemOutcome, ReviewCause};

use crate::made_up_statement::{
    MadeUpStatement, exported_in, same_statements_every_time, statement,
};
use crate::processor::Processor;

fn statement_with_ids() -> impl Strategy<Value = MadeUpStatement> {
    statement(4).prop_map(|mut made_up| {
        for (id, row) in (74_500_001..).zip(&mut made_up.rows) {
            row.id = Some(id);
        }
        made_up
    })
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn a_corrected_amount_is_exported_again_under_the_same_id(
        made_up in statement_with_ids(),
        place in any::<Index>(),
    ) {
        let place = place.index(made_up.rows.len());
        let mut corrected = made_up.clone();
        corrected.rows[place].spent += if made_up.rows[place].spent == -1 { 2 } else { 1 };
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &[&made_up.pdf()]);
        processor.process();
        processor.export(NewAndCorrected);

        processor.add("may", &[&corrected.pdf()]);
        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        prop_assert!(matches!(outcomes[..], [Some(ItemOutcome::Corrected(_))]), "{outcomes:?}");
        let id = made_up.rows[place].id.unwrap().to_string();
        let again = corrected.expected().into_iter().find(|transaction| transaction.id == id);
        let mut expected = made_up.expected();
        expected.extend(again);
        expected.sort();
        prop_assert_eq!(exported_in(&processor.outbox()), expected);
    }

    #[test]
    fn an_id_that_a_bank_printed_twice_is_asked_about(
        made_up in statement_with_ids(),
        place in any::<Index>(),
    ) {
        let mut made_up = made_up;
        made_up.rows.push(made_up.rows[place.index(made_up.rows.len())].clone());
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &[&made_up.pdf()]);

        let outcomes = processor.process();
        processor.export(NewAndCorrected);

        let causes = BTreeSet::from([ReviewCause::BankIdsRepeat]);
        prop_assert_eq!(outcomes, [Some(ItemOutcome::NeedsReview(causes))]);
        prop_assert_eq!(processor.outbox(), Vec::<String>::new());
    }
}
