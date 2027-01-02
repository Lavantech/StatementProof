use std::collections::BTreeSet;

use statementproof_application::HistoryComparison::{Conflict, Corrected, New, Unchanged};
use statementproof_application::HistoryConflict::{
    DetailsForgotten, DiffersFromRecorded, OverlapsAnotherStatement,
};
use statementproof_application::{
    Correction, HistoryComparison, PostedTransaction, StatementKey, StatementRevision,
    VerifiedStatement, compare_with_history,
};
use statementproof_domain::{AmountOwed, Currency, ForeignDetails, MaskedAccount, TransactionKind};

use crate::in_memory_store::InMemoryStore;
use crate::recorded::{day, key, purchase, statement};

fn march() -> StatementKey {
    key(day(3, 1), day(3, 31))
}

fn compare(before: Vec<PostedTransaction>, after: Vec<PostedTransaction>) -> HistoryComparison {
    let before = statement(march(), before);
    compare_with(&statement(march(), after), &[before])
}

fn compare_with(incoming: &VerifiedStatement, recorded: &[VerifiedStatement]) -> HistoryComparison {
    compare_with_history(incoming, &InMemoryStore::holding(recorded)).unwrap()
}

fn corrected(comparison: HistoryComparison) -> Correction {
    let Corrected(correction) = comparison else {
        panic!("the comparison finds no correction");
    };
    correction
}

fn cafe(id: Option<&str>) -> PostedTransaction {
    purchase(id, day(3, 5), "SYNTHETIC CAFE", 450)
}

fn hotel(id: Option<&str>) -> PostedTransaction {
    purchase(id, day(3, 9), "SYNTHETIC HOTEL", 90_000)
}

#[test]
fn a_statement_for_other_days_is_new() {
    let february = statement(key(day(2, 1), day(2, 28)), vec![cafe(None)]);
    let march = statement(march(), vec![cafe(None)]);

    assert_eq!(compare_with(&march, &[]), New);
    assert_eq!(compare_with(&march, &[february]), New);
}

#[test]
fn another_account_or_currency_never_matters() {
    let incoming = statement(march(), vec![cafe(None)]);
    let other_account = StatementKey {
        account: MaskedAccount::from_printed("9876").unwrap(),
        ..march()
    };
    let other_currency = StatementKey {
        currency: Currency::Usd,
        ..march()
    };
    let others = [other_account, other_currency].map(|key| statement(key, Vec::new()));

    assert_eq!(compare_with(&incoming, &others), New);
}

#[test]
fn the_same_statement_again_changes_nothing_in_any_order() {
    let twice = || vec![cafe(None), cafe(None), hotel(Some("h"))];
    let reordered = vec![hotel(Some("h")), cafe(None), cafe(None)];

    assert_eq!(compare(twice(), twice()), Unchanged);
    assert_eq!(compare(twice(), reordered), Unchanged);
    assert_eq!(compare(Vec::new(), Vec::new()), Unchanged);
}

#[test]
fn a_changed_description_is_a_correction_of_that_transaction_only() {
    let renamed = purchase(None, day(3, 9), "SYNTHETIC HOTEL NORTH", 90_000);

    let correction = corrected(compare(
        vec![cafe(None), hotel(None)],
        vec![renamed.clone(), cafe(None)],
    ));

    assert_eq!(
        correction.corrects,
        StatementRevision {
            key: march(),
            revision: 1
        }
    );
    assert_eq!(correction.changed, BTreeSet::from([1]));
    assert_eq!(
        correction.statement.contents().transactions,
        [cafe(None), renamed]
    );
}

#[test]
fn a_changed_amount_is_a_correction_when_the_bank_id_is_the_same() {
    let cheaper = purchase(Some("h"), day(3, 10), "SYNTHETIC HOTEL", 80_000);

    let correction = corrected(compare(
        vec![cafe(Some("c")), hotel(Some("h"))],
        vec![cafe(Some("c")), cheaper.clone()],
    ));

    assert_eq!(correction.changed, BTreeSet::from([1]));
    assert_eq!(correction.statement.contents().transactions[1], cheaper);
}

#[test]
fn a_changed_amount_without_a_bank_id_goes_to_review() {
    let cheaper = purchase(None, day(3, 9), "SYNTHETIC HOTEL", 80_000);

    assert_eq!(
        compare(vec![cafe(None), hotel(None)], vec![cafe(None), cheaper]),
        Conflict(DiffersFromRecorded)
    );
}

#[test]
fn a_bank_id_that_appears_twice_identifies_nothing() {
    let cheaper = purchase(Some("same"), day(3, 9), "SYNTHETIC HOTEL", 80_000);

    assert_eq!(
        compare(
            vec![cafe(Some("same")), hotel(Some("same"))],
            vec![cafe(Some("same")), cheaper]
        ),
        Conflict(DiffersFromRecorded)
    );
}

#[test]
fn bank_ids_that_moved_to_other_transactions_go_to_review() {
    let dinner = |id| purchase(id, day(3, 9), "SYNTHETIC CAFE", 3_000);
    let bakery = |id| purchase(id, day(3, 5), "SYNTHETIC BAKERY", 450);
    let renamed_dinner = purchase(Some("1"), day(3, 9), "SYNTHETIC CAFE NORTH", 3_000);
    let moved = |before, after| {
        assert_eq!(compare(before, after), Conflict(DiffersFromRecorded));
    };

    moved(
        vec![cafe(Some("1")), hotel(Some("2"))],
        vec![hotel(Some("1")), cafe(Some("2"))],
    );
    moved(
        vec![cafe(Some("1")), dinner(Some("2"))],
        vec![dinner(Some("1")), cafe(Some("2"))],
    );
    moved(
        vec![cafe(Some("1")), bakery(Some("2"))],
        vec![bakery(Some("1")), cafe(Some("2"))],
    );
    moved(
        vec![cafe(Some("1")), dinner(Some("2"))],
        vec![renamed_dinner, cafe(Some("2"))],
    );
    moved(
        vec![cafe(Some("1")), hotel(None)],
        vec![hotel(Some("1")), cafe(None)],
    );
    moved(vec![cafe(Some("1"))], vec![hotel(Some("1"))]);
}

#[test]
fn a_correction_may_make_a_transaction_look_like_an_unchanged_one() {
    let dinner = purchase(Some("2"), day(3, 5), "SYNTHETIC CAFE", 3_000);
    let raised = purchase(Some("1"), day(3, 5), "SYNTHETIC CAFE", 3_000);

    let correction = corrected(compare(
        vec![cafe(Some("1")), dinner.clone()],
        vec![raised.clone(), dinner.clone()],
    ));

    assert_eq!(correction.changed, BTreeSet::from([0]));
    assert_eq!(
        correction.statement.contents().transactions,
        [raised, dinner]
    );
}

#[test]
fn a_different_bank_id_is_another_transaction() {
    assert_eq!(
        compare(vec![hotel(Some("h-1"))], vec![hotel(Some("h-2"))]),
        Conflict(DiffersFromRecorded)
    );
}

#[test]
fn a_bank_id_and_a_transaction_date_are_added_and_never_lost() {
    let complete = PostedTransaction {
        transacted: Some(day(3, 8)),
        ..hotel(Some("h"))
    };

    let added = corrected(compare(vec![hotel(None)], vec![complete.clone()]));
    assert_eq!(added.statement.contents().transactions, [complete.clone()]);
    assert_eq!(compare(vec![complete], vec![hotel(None)]), Unchanged);
}

#[test]
fn foreign_details_are_added_and_never_lost() {
    let abroad = PostedTransaction {
        foreign: ForeignDetails {
            currency: Some("USD".to_owned()),
            ..ForeignDetails::default()
        },
        ..hotel(None)
    };
    let with_a_rate = PostedTransaction {
        foreign: ForeignDetails {
            exchange_rate: Some("1.36950".to_owned()),
            ..abroad.foreign.clone()
        },
        ..hotel(None)
    };

    let added = corrected(compare(vec![hotel(None)], vec![abroad.clone()]));
    assert_eq!(added.statement.contents().transactions, [abroad.clone()]);
    assert_eq!(compare(vec![abroad.clone()], vec![hotel(None)]), Unchanged);
    assert_eq!(compare(vec![with_a_rate], vec![abroad]), Unchanged);
}

#[test]
fn a_type_and_a_category_are_added_and_never_lost() {
    let without_details = || PostedTransaction {
        kind: None,
        ..hotel(None)
    };
    let detailed = PostedTransaction {
        category: Some("TRAVEL".to_owned()),
        ..hotel(None)
    };

    let added = corrected(compare(vec![without_details()], vec![detailed.clone()]));
    assert_eq!(added.statement.contents().transactions, [detailed.clone()]);
    assert_eq!(
        compare(vec![detailed.clone()], vec![without_details()]),
        Unchanged
    );
    assert_eq!(
        compare(vec![detailed.clone()], vec![hotel(None)]),
        Unchanged
    );

    let changed = PostedTransaction {
        kind: Some(TransactionKind::CashAdvance),
        category: Some("FUN".to_owned()),
        ..hotel(None)
    };
    let correction = corrected(compare(vec![detailed], vec![changed.clone()]));
    assert_eq!(correction.statement.contents().transactions, [changed]);
}

#[test]
fn equal_purchases_of_one_day_gain_a_type_in_their_order() {
    let without_a_type = || PostedTransaction {
        kind: None,
        ..cafe(None)
    };
    let advance = PostedTransaction {
        kind: Some(TransactionKind::CashAdvance),
        category: Some("CASH".to_owned()),
        ..cafe(None)
    };
    let typed = vec![advance, cafe(None)];

    let added = corrected(compare(
        vec![without_a_type(), without_a_type()],
        typed.clone(),
    ));

    assert_eq!(added.statement.contents().transactions, typed);
}

#[test]
fn equal_purchases_of_one_day_gain_foreign_details_in_their_order() {
    let abroad = |rate: &str| PostedTransaction {
        foreign: ForeignDetails {
            exchange_rate: Some(rate.to_owned()),
            ..ForeignDetails::default()
        },
        ..cafe(None)
    };
    let detailed = vec![abroad("1.50333"), abroad("1.50442")];

    let added = corrected(compare(vec![cafe(None), cafe(None)], detailed.clone()));

    assert_eq!(added.changed, BTreeSet::from([0, 1]));
    assert_eq!(added.statement.contents().transactions, detailed);
    assert_eq!(compare(detailed, vec![cafe(None), cafe(None)]), Unchanged);
}

#[test]
fn two_purchases_of_one_amount_on_one_day_are_never_guessed_apart() {
    let shop = |name| purchase(None, day(3, 5), name, 450);

    assert_eq!(
        compare(
            vec![shop("NORTH"), shop("SOUTH")],
            vec![shop("NORTH CAFE"), shop("SOUTH CAFE")]
        ),
        Conflict(DiffersFromRecorded)
    );
    let one_renamed = corrected(compare(
        vec![shop("NORTH"), shop("SOUTH")],
        vec![shop("NORTH"), shop("SOUTH CAFE")],
    ));
    assert_eq!(one_renamed.changed, BTreeSet::from([1]));
}

#[test]
fn an_added_or_missing_transaction_goes_to_review() {
    let both = vec![cafe(None), hotel(None)];

    assert_eq!(
        compare(both.clone(), vec![cafe(None)]),
        Conflict(DiffersFromRecorded)
    );
    assert_eq!(
        compare(vec![cafe(None)], both),
        Conflict(DiffersFromRecorded)
    );
}

#[test]
fn a_changed_balance_is_a_correction_without_changed_transactions() {
    let before = statement(march(), vec![cafe(None)]);
    let mut contents = before.contents().clone();
    contents.opening_balance = AmountOwed::from_cents(0);
    contents.closing_balance = AmountOwed::from_cents(450);
    let after = VerifiedStatement::from_record(contents).unwrap();

    let correction = corrected(compare_with(&after, std::slice::from_ref(&before)));

    assert_eq!(correction.changed, BTreeSet::new());
    assert_eq!(correction.statement, after);
}

#[test]
fn statements_that_share_days_go_to_review() {
    let earlier = statement(key(day(2, 15), day(3, 2)), Vec::new());
    let inside = statement(key(day(3, 10), day(3, 20)), Vec::new());
    let march = statement(march(), Vec::new());

    for overlapping in [earlier, inside] {
        assert_eq!(
            compare_with(&march, std::slice::from_ref(&overlapping)),
            Conflict(OverlapsAnotherStatement)
        );
        assert_eq!(
            compare_with(&march, &[overlapping, march.clone()]),
            Conflict(OverlapsAnotherStatement)
        );
    }
}

#[test]
fn statements_may_meet_on_one_day_when_the_balance_carries_over() {
    let march = statement(march(), vec![cafe(None)]);
    let closing = march.contents().closing_balance;
    let april = |opening: i64| {
        let contents = statement(key(day(3, 31), day(4, 30)), Vec::new());
        let mut contents = contents.contents().clone();
        contents.opening_balance = AmountOwed::from_cents(opening);
        contents.closing_balance = AmountOwed::from_cents(opening);
        VerifiedStatement::from_record(contents).unwrap()
    };
    let continues = april(closing.cents());
    let starts_elsewhere = april(1);

    assert_eq!(compare_with(&continues, std::slice::from_ref(&march)), New);
    assert_eq!(compare_with(&march, std::slice::from_ref(&continues)), New);
    assert_eq!(
        compare_with(&starts_elsewhere, std::slice::from_ref(&march)),
        Conflict(OverlapsAnotherStatement)
    );
    assert_eq!(
        compare_with(&march, std::slice::from_ref(&starts_elsewhere)),
        Conflict(OverlapsAnotherStatement)
    );
}

#[test]
fn a_statement_whose_details_were_forgotten_cannot_be_compared() {
    let march = statement(march(), vec![cafe(None)]);
    let mut store = InMemoryStore::holding(std::slice::from_ref(&march));
    store.forget_details();

    assert_eq!(
        compare_with_history(&march, &store),
        Ok(Conflict(DetailsForgotten))
    );
}
