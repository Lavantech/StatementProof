use std::collections::BTreeSet;

use proptest::prelude::{prop_assert, prop_assert_eq, prop_assume};
use proptest::proptest;
use proptest::sample::select;
use statementproof_application::ExportScope::Everything;
use statementproof_application::{
    AssessmentRules, ConfirmedStatement, DecisionProblem, ItemOutcome, ItemResult,
    MissingPostingDates, ReviewCause, decide, review_statements,
};
use statementproof_domain::{AmountOwed, Date, MaskedAccount, StatementPeriod};
use statementproof_pdf_statements::PdfStatementReader;

use crate::made_up_statement::{
    MadeUpStatement, exported_in, same_statements_every_time, statement,
};
use crate::processor::Processor;

const RULES: AssessmentRules<'_> = AssessmentRules {
    missing_posting_dates: MissingPostingDates::BlockExport,
    proposals: &PdfStatementReader,
    ai: None,
};
const MAY: usize = 4;

fn in_one_column(made_up: &MadeUpStatement, minus_means: &str) -> String {
    let csv = made_up.csv();
    let rows = csv.lines().skip(1).map(|line| {
        let (row, credit) = line.rsplit_once(',').unwrap();
        let (row, debit) = row.rsplit_once(',').unwrap();
        let (plus, minus) = if minus_means == "payment" {
            (debit, credit)
        } else {
            (credit, debit)
        };
        let sign = if minus.is_empty() { "" } else { "-" };
        format!("{row},{sign}{plus}{minus}\n")
    });
    let names = "Transaction ID,Transaction Date,Posting Date,Description,Amount (CAD)\n";
    [names.to_owned()].into_iter().chain(rows).collect()
}

fn type_balances(processor: &Processor, opening: i64, closing: i64) -> Result<(), DecisionProblem> {
    let mut store = processor.store();
    let review = review_statements(processor.take_in(), &RULES, &store).unwrap();
    let day = |day| Date::new(2026, 5, day).unwrap();
    let mut decision = review.items[0].next_decision.clone();
    decision.statement = ConfirmedStatement {
        account: MaskedAccount::from_printed("1234"),
        period: StatementPeriod::new(day(1), day(28)),
        opening_balance: Some(AmountOwed::from_cents(opening)),
        closing_balance: Some(AmountOwed::from_cents(closing)),
        balance_date: Some(day(28)),
        ..ConfirmedStatement::default()
    };
    decide(&decision, |_| Ok(processor.take_in()), &RULES, &mut store)
}

fn only_the_direction_is_open(refused: Result<(), DecisionProblem>) -> bool {
    let open = BTreeSet::from([ReviewCause::DirectionUnproven]);
    matches!(refused, Err(DecisionProblem::StillBlocked(blocked))
        if blocked.assessment.result == ItemResult::NeedsReview(open))
}

fn purchases_and_payments(made_up: &MadeUpStatement) -> (usize, usize) {
    let purchases = made_up.rows.iter().filter(|row| row.spent > 0).count();
    (purchases, made_up.rows.len() - purchases)
}

proptest! {
    #![proptest_config(same_statements_every_time())]

    #[test]
    fn a_pair_is_exported_the_right_way_round_without_a_question(
        made_up in statement(MAY),
        minus_means in select(&["payment", "purchase"][..]),
    ) {
        prop_assume!(made_up.opening != made_up.closing());
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add("may", &in_one_column(&made_up, minus_means), &made_up.pdf());

        let outcomes = processor.process();
        processor.export(Everything);

        prop_assert!(matches!(outcomes[..], [Some(ItemOutcome::Recorded(_))]), "{outcomes:?}");
        prop_assert_eq!(exported_in(&processor.outbox()), made_up.expected());
    }

    #[test]
    fn a_csv_alone_is_exported_the_right_way_round_or_asked_about(
        made_up in statement(MAY),
        minus_means in select(&["payment", "purchase"][..]),
    ) {
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add_csv("may", &in_one_column(&made_up, minus_means));

        let answered = type_balances(&processor, made_up.opening, made_up.closing());
        processor.process();
        processor.export(Everything);

        let (purchases, payments) = purchases_and_payments(&made_up);
        if purchases > payments && made_up.opening != made_up.closing() {
            prop_assert_eq!(answered, Ok(()));
            prop_assert_eq!(exported_in(&processor.outbox()), made_up.expected());
        } else {
            prop_assert!(only_the_direction_is_open(answered));
            prop_assert_eq!(processor.outbox(), Vec::<String>::new());
        }
    }

    #[test]
    fn balances_typed_in_the_wrong_order_never_turn_purchases_into_payments(
        made_up in statement(MAY),
        minus_means in select(&["payment", "purchase"][..]),
    ) {
        let (purchases, payments) = purchases_and_payments(&made_up);
        prop_assume!(purchases >= payments);
        let root = tempfile::tempdir().unwrap();
        let processor = Processor::in_folder(root.path());
        processor.add_csv("may", &in_one_column(&made_up, minus_means));

        let answered = type_balances(&processor, made_up.closing(), made_up.opening);
        processor.process();
        processor.export(Everything);

        prop_assert!(only_the_direction_is_open(answered));
        prop_assert_eq!(processor.outbox(), Vec::<String>::new());
    }
}
