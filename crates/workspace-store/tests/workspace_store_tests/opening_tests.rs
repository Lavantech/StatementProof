use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use crate::ai_records_tests::purchase;
use crate::exports::export;
use crate::state::{
    State, cafe, detailed_purchase, everything_in, key, pdf, record, refund, statement,
};
use statementproof_application::Confirmation::{Direction, NoBankIds};
use statementproof_application::{
    ConfirmedStatement, DecisionStore, ItemResult, OwnerDecision, PostedTransaction, ProposalStore,
    ProposedTransaction, StatementHistory,
};
use statementproof_domain::TransactionKind;
use statementproof_workspace_store::Retention::Persistent;
use statementproof_workspace_store::{OpenProblem, WorkspaceStore};

fn open(state: &State) -> Result<WorkspaceStore, OpenProblem> {
    WorkspaceStore::open(state.file().parent().unwrap(), Persistent)
}

#[test]
fn a_new_database_is_only_readable_by_its_owner() {
    let state = State::new();
    record(
        &mut state.open(),
        &statement(key("1234", 3), vec![cafe(), refund()]),
    );

    let mode = fs::metadata(state.file()).unwrap().permissions().mode();

    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_restored_database_becomes_private_again() {
    let state = State::new();
    drop(state.open());
    fs::set_permissions(state.file(), Permissions::from_mode(0o644)).unwrap();

    drop(state.open());

    let mode = fs::metadata(state.file()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn opening_again_keeps_the_version_and_the_data() {
    let state = State::new();
    record(&mut state.open(), &statement(key("1234", 3), vec![cafe()]));
    let version = || -> i64 {
        state
            .raw()
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap()
    };
    let before = version();

    assert_eq!(state.open().statements().unwrap().len(), 1);

    assert_eq!(before, 6);
    assert_eq!(version(), before);
}

fn go_back_to_version(state: &State, version: i64) {
    let raw = state.raw();
    let change = |command: &str| raw.execute_batch(command).unwrap();
    change("DROP INDEX exports_of_a_statement");
    change(
        "DROP VIEW current_exports;
        ALTER TABLE exports DROP COLUMN folder;
        CREATE VIEW current_exports AS SELECT * FROM exports;",
    );
    if version < 4 {
        change("DROP TABLE export_folder");
    }
    if version < 3 {
        for table in ["ai_proposals", "transaction_revisions"] {
            change(&format!("ALTER TABLE {table} DROP COLUMN kind"));
            change(&format!("ALTER TABLE {table} DROP COLUMN category"));
        }
        change(
            "ALTER TABLE ai_proposals ADD COLUMN direction TEXT NOT NULL DEFAULT 'increases_debt'
                CHECK (direction IN ('increases_debt', 'reduces_debt'));
            UPDATE ai_proposals SET direction = 'reduces_debt' WHERE amount LIKE '-%';",
        );
    }
    if version == 1 {
        for table in ["ai_proposals", "transaction_revisions"] {
            for column in ["foreign_amount", "foreign_currency", "exchange_rate"] {
                change(&format!("ALTER TABLE {table} DROP COLUMN {column}"));
            }
        }
    }
    raw.pragma_update(None, "user_version", version).unwrap();
}

fn without_a_type(transaction: PostedTransaction) -> PostedTransaction {
    PostedTransaction {
        kind: None,
        ..transaction
    }
}

#[test]
fn a_database_of_an_older_version_keeps_its_statements() {
    for version in [1, 2, 3] {
        let state = State::new();
        let march = [cafe(), refund()].map(without_a_type);
        record(
            &mut state.open(),
            &statement(key("1234", 3), march.to_vec()),
        );
        let recorded = everything_in(&state.open());
        go_back_to_version(&state, version);

        let mut store = state.open();

        assert_eq!(everything_in(&store), recorded);
        let april = statement(key("1234", 4), vec![detailed_purchase()]);
        record(&mut store, &april);
        let statements = everything_in(&state.open());
        assert_eq!(statements[1].1.as_ref(), Some(&april));
        assert_eq!(store.export_folder(), Ok(None));
    }
}

#[test]
fn an_older_export_is_looked_for_in_the_folder_chosen_then() {
    for folder in [Some(Path::new("/budget")), None] {
        let state = State::new();
        let mut store = state.open();
        record(&mut store, &statement(key("1234", 3), vec![cafe()]));
        export(&mut store, 1, &[0]).unwrap();
        if let Some(folder) = folder {
            store.choose_export_folder(folder).unwrap();
        }
        drop(store);
        go_back_to_version(&state, 4);

        let statements = state.open().statements().unwrap();

        let [earlier] = &statements[0].exports[..] else {
            panic!("{statements:?}");
        };
        assert_eq!(earlier.folder.as_deref(), folder);
        assert_eq!(earlier.positions, BTreeSet::from([0]));
    }
}

#[test]
fn an_older_reading_is_kept_for_a_recorded_statement_and_made_again_for_a_waiting_one() {
    let state = State::new();
    let mut store = state.open();
    let answered = |amount: &str| ProposedTransaction {
        amount: amount.to_owned(),
        ..purchase()
    };
    for (number, amounts) in [(1, ["$4.50", "-$0.07"]), (2, ["$4.50", "-$0.07"])] {
        let answers = amounts.map(answered);
        store.record_proposals(&pdf(number), 1, &answers).unwrap();
        let decision = OwnerDecision {
            pdf: pdf(number),
            revision: 1,
            statement: ConfirmedStatement {
                confirmations: BTreeSet::from([Direction, NoBankIds]),
                ..ConfirmedStatement::default()
            },
        };
        store.record_decision(&decision).unwrap();
    }
    let march = statement(key("1234", 3), vec![cafe(), refund()]);
    store
        .record_result(&pdf(1), &ItemResult::New(march))
        .unwrap();
    drop(store);
    go_back_to_version(&state, 2);

    let store = state.open();

    let kinds: Vec<TransactionKind> = store.proposals(&pdf(1)).unwrap()[&1]
        .iter()
        .map(|proposal| proposal.kind)
        .collect();
    assert_eq!(
        kinds,
        [TransactionKind::OtherCharge, TransactionKind::OtherCredit]
    );
    assert_eq!(store.pages_read(&pdf(2)).unwrap(), BTreeSet::new());
    assert_eq!(state.count("ai_proposals"), 2);
    let decisions = store.decisions().unwrap();
    let confirmed = |number| decisions.confirmed(&pdf(number)).confirmations;
    assert_eq!(confirmed(1), BTreeSet::from([Direction, NoBankIds]));
    assert_eq!(confirmed(2), BTreeSet::from([NoBankIds]));
}

#[test]
fn a_database_from_a_newer_version_is_left_alone() {
    let state = State::new();
    drop(state.open());
    state
        .raw()
        .pragma_update(None, "user_version", 1_000)
        .unwrap();
    let before = fs::read(state.file()).unwrap();

    assert_eq!(open(&state).unwrap_err(), OpenProblem::FromANewerVersion);

    assert_eq!(fs::read(state.file()).unwrap(), before);
}

#[test]
fn a_migration_that_fails_leaves_the_database_as_it_was() {
    let state = State::new();
    state
        .raw()
        .execute("CREATE TABLE exports (unexpected TEXT)", [])
        .unwrap();

    assert_eq!(open(&state).unwrap_err(), OpenProblem::Damaged);

    assert_eq!(state.count("sqlite_schema"), 1);
}

#[test]
fn a_file_that_is_not_a_database_is_refused_and_kept() {
    let state = State::new();
    let text = "not a database ".repeat(100);
    fs::write(state.file(), &text).unwrap();

    assert!(open(&state).is_err());

    assert_eq!(fs::read_to_string(state.file()).unwrap(), text);
}

#[test]
fn a_link_in_place_of_the_database_is_refused() {
    let (state, other) = (State::new(), State::new());
    drop(other.open());
    symlink(other.file(), state.file()).unwrap();

    assert_eq!(open(&state).unwrap_err(), OpenProblem::Unavailable);
}

#[test]
fn a_missing_folder_is_reported() {
    let folder = State::new().file();

    assert_eq!(
        WorkspaceStore::open(&folder, Persistent).unwrap_err(),
        OpenProblem::Unavailable
    );
}

#[test]
fn two_workspaces_never_see_each_other() {
    let (personal, business) = (State::new(), State::new());
    record(
        &mut personal.open(),
        &statement(key("1234", 3), vec![cafe()]),
    );

    assert_eq!(business.open().statements().unwrap(), []);
    assert_eq!(personal.open().statements().unwrap().len(), 1);
}
