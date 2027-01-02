use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;

use crate::correction::correction;
use crate::exports::{export, export_as, exported, not_exported};
use crate::state::{
    State, abroad, cafe, day, detailed_purchase, everything_in, key, pdf, record, refund, statement,
};
use statementproof_application::ExportFormat::{Csv, Ofx, Xlsx};
use statementproof_application::{
    ItemResult, PostedTransaction, RecordedBalances, RecordedStatement, StatementHistory,
    StatementKey, StatementRevision, StoreProblem, VerifiedStatement,
};
use statementproof_domain::{Currency, ForeignDetails, MaskedAccount, Money, StatementPeriod};

fn march() -> VerifiedStatement {
    statement(key("1234", 3), vec![cafe(), refund()])
}

fn renamed_refund() -> VerifiedStatement {
    let renamed = PostedTransaction {
        description: "SYNTHETIC REFUND NORTH".to_owned(),
        ..refund()
    };
    statement(key("1234", 3), vec![cafe(), renamed])
}

fn recorded(statement: &VerifiedStatement, revision: u32) -> RecordedStatement {
    let contents = statement.contents();
    RecordedStatement {
        revision: StatementRevision {
            key: contents.key.clone(),
            revision,
        },
        opening_balance: contents.opening_balance,
        closing_balance: contents.closing_balance,
        transactions: Some(contents.transactions.len()),
        exports: Vec::new(),
    }
}

fn kept(
    statement: &VerifiedStatement,
    revision: u32,
) -> [(RecordedStatement, Option<VerifiedStatement>); 1] {
    [(recorded(statement, revision), Some(statement.clone()))]
}

#[test]
fn a_statement_reads_back_the_same_after_a_restart() {
    let state = State::new();
    record(&mut state.open(), &march());

    assert_eq!(everything_in(&state.open()), kept(&march(), 1));
}

#[test]
fn types_and_categories_read_back_the_same_after_a_restart() {
    let without_a_type = PostedTransaction {
        kind: None,
        ..refund()
    };
    let transactions = vec![detailed_purchase(), without_a_type, refund()];
    let state = State::new();
    let statement = statement(key("1234", 3), transactions);
    record(&mut state.open(), &statement);

    assert_eq!(everything_in(&state.open()), kept(&statement, 1));
}

#[test]
fn foreign_details_read_back_the_same_after_a_restart() {
    let only_the_currency = ForeignDetails {
        currency: Some("USD".to_owned()),
        ..ForeignDetails::default()
    };
    let bought = |foreign| PostedTransaction { foreign, ..cafe() };
    let transactions = vec![bought(abroad()), bought(only_the_currency), refund()];
    let state = State::new();
    let statement = statement(key("1234", 3), transactions);
    record(&mut state.open(), &statement);

    assert_eq!(everything_in(&state.open()), kept(&statement, 1));
}

#[test]
fn statements_of_an_account_are_found_by_any_day_they_share() {
    let state = State::new();
    let mut store = state.open();
    let in_dollars = StatementKey {
        currency: Currency::Usd,
        ..key("1234", 3)
    };
    let other_card = statement(key("9876", 3), vec![cafe()]);
    record(&mut store, &other_card);
    record(&mut store, &statement(key("1234", 4), Vec::new()));
    record(&mut store, &march());
    record(&mut store, &statement(in_dollars.clone(), Vec::new()));
    let find = |digits, first, last| {
        let account = MaskedAccount::from_printed(digits).unwrap();
        let period = StatementPeriod::new(first, last).unwrap();
        let found = store.balances_sharing_days(&account, period).unwrap();
        let keys = found.into_iter().map(|found| found.revision.key);
        keys.collect::<Vec<_>>()
    };

    let in_march = [key("1234", 3), in_dollars];
    assert_eq!(find("1234", day(3, 28), day(3, 31)), in_march);
    assert_eq!(find("1234", day(1, 1), day(3, 1)), in_march);
    assert_eq!(find("1234", day(4, 28), day(12, 31)), [key("1234", 4)]);
    assert_eq!(find("1234", day(1, 1), day(2, 28)), []);
    assert_eq!(find("9876", day(1, 1), day(12, 31)), [key("9876", 3)]);
    assert_eq!(store.statements().unwrap().len(), 4);
}

#[test]
fn every_currency_of_an_account_is_found() {
    let state = State::new();
    let mut store = state.open();
    let in_dollars = |digits| StatementKey {
        currency: Currency::Usd,
        ..key(digits, 4)
    };
    record(&mut store, &march());
    record(&mut store, &statement(key("1234", 4), Vec::new()));
    record(&mut store, &statement(in_dollars("1234"), Vec::new()));
    record(&mut store, &statement(in_dollars("9876"), Vec::new()));
    let currencies = |digits| {
        let account = MaskedAccount::from_printed(digits).unwrap();
        store.recorded_currencies(&account).unwrap()
    };

    let both = BTreeSet::from([Currency::Cad, Currency::Usd]);
    assert_eq!(currencies("1234"), both);
    assert_eq!(currencies("9876"), BTreeSet::from([Currency::Usd]));
    assert_eq!(currencies("5678"), BTreeSet::new());
}

#[test]
fn the_balances_of_a_statement_are_found_without_its_details() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &march());
    let march = march();
    let contents = march.contents();

    let found = store.balances_sharing_days(&contents.key.account, contents.key.period);

    let balances = RecordedBalances {
        revision: recorded(&march, 1).revision,
        opening_balance: contents.opening_balance,
        closing_balance: contents.closing_balance,
        is_forgotten: false,
    };
    assert_eq!(found, Ok(vec![balances]));
}

#[test]
fn bank_ids_of_the_other_statements_of_an_account_are_found() {
    let state = State::new();
    let mut store = state.open();
    let with_id = |id: &str| PostedTransaction {
        bank_id: Some(id.to_owned()),
        ..cafe()
    };
    let without_id = PostedTransaction {
        bank_id: None,
        ..cafe()
    };
    let in_dollars = StatementKey {
        currency: Currency::Usd,
        ..key("1234", 3)
    };
    let march = statement(key("1234", 3), vec![with_id("m1"), without_id]);
    record(&mut store, &march);
    record(&mut store, &statement(key("1234", 4), vec![with_id("a1")]));
    record(
        &mut store,
        &statement(key("9876", 3), vec![with_id("other")]),
    );
    let ids = |statement| store.bank_ids_outside(&statement).unwrap();

    assert_eq!(ids(key("1234", 3)), BTreeSet::from(["a1".to_owned()]));
    assert_eq!(ids(key("1234", 4)), BTreeSet::from(["m1".to_owned()]));
    assert_eq!(ids(key("9876", 3)), BTreeSet::new());
    assert_eq!(ids(in_dollars), BTreeSet::new());
}

#[test]
fn a_correction_is_a_new_revision_and_keeps_the_first_one() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &march());

    store
        .record_result(&pdf(1), &correction(renamed_refund(), &[1]))
        .unwrap();

    assert_eq!(everything_in(&store), kept(&renamed_refund(), 2));
    let first_revision = recorded(&march(), 1).revision;
    assert_eq!(
        store.details(&first_revision),
        Err(StoreProblem::ChangedMeanwhile)
    );
    assert_eq!(state.count("statement_revisions"), 2);
    assert_eq!(state.count("transaction_revisions"), 3);
    let first: String = state
        .raw()
        .query_row(
            "SELECT description FROM transaction_revisions WHERE position = 1 AND revision = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(first, "SYNTHETIC REFUND");
}

#[test]
fn a_recorded_revision_cannot_be_changed_or_deleted() {
    let state = State::new();
    record(&mut state.open(), &march());

    for change in [
        "UPDATE statement_revisions SET closing_cents = 0",
        "DELETE FROM statement_revisions",
        "UPDATE transaction_revisions SET cents = 0",
        "DELETE FROM transaction_revisions",
    ] {
        assert!(state.raw().execute(change, []).is_err(), "{change}");
    }
}

#[test]
fn only_exported_transactions_count_as_exported() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &march());

    export(&mut store, 1, &[0]).unwrap();
    assert_eq!(not_exported(&store), [1]);
    export(&mut store, 1, &[0, 1]).unwrap();

    assert_eq!(not_exported(&state.open()), [0; 0]);
}

#[test]
fn every_format_remembers_its_own_exports() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &march());

    export_as(Csv, &mut store, 1, &[0]).unwrap();
    export_as(Ofx, &mut store, 1, &[0, 1]).unwrap();
    export_as(Ofx, &mut store, 1, &[1]).unwrap();

    let store = state.open();
    assert_eq!(
        exported(&store),
        [(Ofx, BTreeSet::from([0, 1])), (Csv, BTreeSet::from([0]))]
    );
}

#[test]
fn a_correction_has_to_be_exported_again_in_every_format() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &march());
    for format in [Ofx, Csv, Xlsx] {
        export_as(format, &mut store, 1, &[0, 1]).unwrap();
    }
    store
        .record_result(&pdf(1), &correction(renamed_refund(), &[1]))
        .unwrap();

    export_as(Csv, &mut store, 2, &[1]).unwrap();

    assert_eq!(
        exported(&store),
        [
            (Ofx, BTreeSet::from([0])),
            (Csv, BTreeSet::from([0, 1])),
            (Xlsx, BTreeSet::from([0]))
        ]
    );
}

#[test]
fn an_export_only_counts_for_its_own_statement() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &statement(key("1234", 4), vec![cafe()]));
    record(&mut store, &march());

    export(&mut store, 1, &[0, 1]).unwrap();

    let open: Vec<usize> = store
        .statements()
        .unwrap()
        .iter()
        .map(|recorded| recorded.never_exported().len())
        .collect();
    assert_eq!(open, [0, 1]);
}

#[test]
fn a_database_that_cannot_be_used_is_not_mistaken_for_a_conflict() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &march());
    let file = state.file();
    let folder = file.parent().unwrap();

    fs::set_permissions(folder, Permissions::from_mode(0o500)).unwrap();
    let refused = export(&mut store, 1, &[0]);
    fs::set_permissions(folder, Permissions::from_mode(0o700)).unwrap();

    assert_eq!(refused.unwrap_err(), StoreProblem::Unavailable);
    assert_eq!(not_exported(&store), [0, 1]);
}

#[test]
fn a_corrected_transaction_has_to_be_exported_again() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &march());
    export(&mut store, 1, &[0, 1]).unwrap();

    store
        .record_result(&pdf(1), &correction(renamed_refund(), &[1]))
        .unwrap();

    assert_eq!(not_exported(&store), [1]);
}

#[test]
fn an_export_of_an_earlier_revision_does_not_cover_a_correction() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &march());
    store
        .record_result(&pdf(1), &correction(renamed_refund(), &[1]))
        .unwrap();

    export(&mut store, 1, &[0, 1]).unwrap();
    assert_eq!(not_exported(&store), [1]);
    export(&mut store, 2, &[1]).unwrap();

    assert_eq!(not_exported(&store), [0; 0]);
}

#[test]
fn an_export_of_something_unknown_is_not_recorded() {
    let state = State::new();
    let mut store = state.open();
    assert_eq!(
        export(&mut store, 1, &[0]).unwrap_err(),
        StoreProblem::ChangedMeanwhile
    );
    record(&mut store, &march());

    assert_eq!(
        export(&mut store, 1, &[0, 2]).unwrap_err(),
        StoreProblem::ChangedMeanwhile
    );

    assert_eq!(state.count("exports"), 0);
    assert_eq!(not_exported(&store), [0, 1]);
}

#[test]
fn two_processes_cannot_record_the_same_statement_twice() {
    let state = State::new();
    let (mut one, mut other) = (state.open(), state.open());
    record(&mut one, &march());

    let refused = other.record_result(&pdf(1), &ItemResult::New(march()));

    assert_eq!(refused, Err(StoreProblem::ChangedMeanwhile));
    assert_eq!(other.statements().unwrap().len(), 1);
}

#[test]
fn an_unchanged_statement_has_to_exist() {
    let state = State::new();
    let mut store = state.open();
    let unchanged = ItemResult::Unchanged(key("1234", 3));
    let refused = store.record_result(&pdf(1), &unchanged);
    assert_eq!(refused, Err(StoreProblem::ChangedMeanwhile));

    record(&mut store, &march());

    assert_eq!(store.record_result(&pdf(1), &unchanged), Ok(()));
}

#[test]
fn two_processes_cannot_correct_the_same_revision_twice() {
    let state = State::new();
    let mut store = state.open();
    record(&mut store, &march());
    store
        .record_result(&pdf(1), &correction(renamed_refund(), &[1]))
        .unwrap();

    assert_eq!(
        store.record_result(&pdf(1), &correction(renamed_refund(), &[1])),
        Err(StoreProblem::ChangedMeanwhile)
    );
}

#[test]
fn a_changed_database_is_reported_as_damaged() {
    for change in [
        "UPDATE transaction_revisions SET cents = -451 WHERE position = 0",
        "UPDATE transaction_revisions SET posted = '2026-02-30' WHERE position = 0",
        "UPDATE statements SET currency = 'XYZ'",
        "UPDATE statements SET account_digits = 'abcd'",
    ] {
        let state = State::new();
        record(&mut state.open(), &march());
        let raw = state.raw();
        raw.execute("DROP TRIGGER transaction_revisions_never_change", [])
            .unwrap();
        raw.execute(change, []).unwrap();

        let store = state.open();
        let details = store.statements().and_then(|statements| {
            let statement = &statements[0].revision;
            store.details(statement)
        });
        assert_eq!(details, Err(StoreProblem::Damaged), "{change}");
    }
}

#[test]
fn an_amount_at_the_limit_is_kept_exactly() {
    let huge = PostedTransaction {
        amount: Money::from_cents(-(i64::MAX - 10_000), Currency::Cad),
        ..cafe()
    };
    let state = State::new();
    let largest = statement(key("1234", 3), vec![huge]);
    record(&mut state.open(), &largest);

    assert_eq!(everything_in(&state.open()), kept(&largest, 1));
}
