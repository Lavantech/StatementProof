use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use crate::exports::exported;
use crate::state::{State, cafe, key, record, refund, statement};
use statementproof_application::ExportFormat::Ofx;
use statementproof_application::{DecisionStore, OwnerDecisions, StatementHistory};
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

#[test]
fn a_database_without_the_review_tables_is_extended() {
    let state = State::new();
    let older = state.raw();
    older
        .execute_batch(include_str!("../../src/migrations/0001_initial.sql"))
        .unwrap();
    older.pragma_update(None, "user_version", 1).unwrap();
    older
        .execute_batch(
            "INSERT INTO statements (id, account_digits, currency, first_day, last_day)
            VALUES (1, '1234', 'CAD', '2026-03-01', '2026-03-28');
            INSERT INTO statement_revisions
                (statement, revision, opening_cents, closing_cents, balance_date)
            VALUES (1, 1, 10000, 10000, '2026-03-28');",
        )
        .unwrap();
    drop(older);

    let store = state.open();

    assert_eq!(store.statements().unwrap().len(), 1);
    assert_eq!(store.decisions().unwrap(), OwnerDecisions::default());
}

#[test]
fn an_export_from_before_there_were_formats_counts_as_ofx() {
    let state = State::new();
    let older = state.raw();
    for migration in [
        include_str!("../../src/migrations/0001_initial.sql"),
        include_str!("../../src/migrations/0002_review.sql"),
        include_str!("../../src/migrations/0003_ai_readings.sql"),
        include_str!("../../src/migrations/0004_column_matches.sql"),
        include_str!("../../src/migrations/0005_confirmations.sql"),
    ] {
        older.execute_batch(migration).unwrap();
    }
    older.pragma_update(None, "user_version", 5).unwrap();
    older
        .execute_batch(
            "INSERT INTO statements (id, account_digits, currency, first_day, last_day)
            VALUES (1, '1234', 'CAD', '2026-03-01', '2026-03-28');
            INSERT INTO statement_revisions
                (statement, revision, opening_cents, closing_cents, balance_date)
            VALUES (1, 1, 10000, 10450, '2026-03-28');
            INSERT INTO transaction_revisions
                (statement, position, revision, posted, cents, description)
            VALUES (1, 0, 1, '2026-03-05', -450, 'SYNTHETIC CAFE');
            INSERT INTO exports (id, statement, revision, file_name, file_sha256)
            VALUES (1, 1, 1, 'card-1234.ofx', zeroblob(32));
            INSERT INTO exported_transactions (export, statement, position, revision)
            VALUES (1, 1, 0, 1);",
        )
        .unwrap();
    drop(older);

    assert_eq!(exported(&state.open()), [(Ofx, BTreeSet::from([0]))]);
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
        .execute("CREATE TABLE job_items (unexpected TEXT)", [])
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
