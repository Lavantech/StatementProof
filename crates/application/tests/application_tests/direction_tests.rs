use std::collections::BTreeSet;

use statementproof_application::{
    Confirmation, ConfirmedStatement, ItemResult, ReviewCause, StatementEvidence, assess_pdf,
};

use crate::made_up_reading::RULES;
use crate::pdfs::{Printed, answered, pdf_listing, store_of_read, without_signs};

fn assess(
    printed: &[Printed],
    change: fn(&mut StatementEvidence),
    confirmations: BTreeSet<Confirmation>,
) -> ItemResult {
    let pdf = pdf_listing(1, printed, change);
    let confirmed = ConfirmedStatement {
        confirmations,
        ..ConfirmedStatement::default()
    };
    let decisions = [answered(&pdf, confirmed)].into_iter().collect();
    assess_pdf(&pdf, &decisions, &RULES, &store_of_read(&[&pdf]))
        .unwrap()
        .result
}

fn cents_accepted(result: &ItemResult) -> Vec<i64> {
    let ItemResult::New(statement) = result else {
        panic!("the statement was not accepted");
    };
    let transactions = &statement.contents().transactions;
    transactions.iter().map(|row| row.amount.cents()).collect()
}

fn asks_for_the_direction(result: &ItemResult) -> bool {
    *result == ItemResult::NeedsReview(BTreeSet::from([ReviewCause::DirectionUnproven]))
}

#[test]
fn a_purchase_and_a_refund_that_could_be_swapped_are_asked_about() {
    for printed in [
        &[("CAFE", -450), ("SHOP", 450)][..],
        &[("CAFE", -450), ("SHOP", -300), ("CAFE", 450)],
    ] {
        let unanswered = assess(printed, without_signs, BTreeSet::new());
        assert!(asks_for_the_direction(&unanswered));

        let answered = assess(
            printed,
            without_signs,
            BTreeSet::from([Confirmation::Direction]),
        );
        let expected: Vec<i64> = printed.iter().map(|(_, cents)| *cents).collect();
        assert_eq!(cents_accepted(&answered), expected);
    }
}

#[test]
fn a_statement_that_ends_where_it_began_could_be_turned_around() {
    let there_and_back = [("CAFE", -300), ("SHOP", -150), ("THANK YOU", 450)];

    assert!(asks_for_the_direction(&assess(
        &there_and_back,
        without_signs,
        BTreeSet::new()
    )));
}

#[test]
fn printed_signs_and_balances_prove_the_direction() {
    let nothing = BTreeSet::new;
    let swappable = [("CAFE", -450), ("SHOP", 450)];
    let printed_signs = assess(&swappable, |_| {}, nothing());
    assert_eq!(cents_accepted(&printed_signs), [-450, 450]);

    for proven_by_the_balances in [
        &[("CAFE", -450), ("THANK YOU", 100)][..],
        &[("CAFE", -450), ("SHOP", -450)],
        &[("CAFE", 0), ("SHOP", 0)],
        &[],
    ] {
        let result = assess(proven_by_the_balances, without_signs, nothing());
        assert_eq!(cents_accepted(&result).len(), proven_by_the_balances.len());
    }
}
