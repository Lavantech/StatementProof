use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

use crate::state::{State, abroad, cafe, key, record, refund, statement};
use statementproof_application::{PostedTransaction, StatementHistory};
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

    assert_eq!(before, 2);
    assert_eq!(version(), before);
}

#[test]
fn a_database_from_before_foreign_details_keeps_its_statements() {
    let state = State::new();
    let march = statement(key("1234", 3), vec![cafe(), refund()]);
    record(&mut state.open(), &march);
    let recorded = state.open().statements().unwrap();
    let raw = state.raw();
    for table in ["ai_proposals", "transaction_revisions"] {
        for column in ["foreign_amount", "foreign_currency", "exchange_rate"] {
            raw.execute(&format!("ALTER TABLE {table} DROP COLUMN {column}"), [])
                .unwrap();
        }
    }
    raw.pragma_update(None, "user_version", 1).unwrap();
    drop(raw);

    let mut store = state.open();

    assert_eq!(store.statements().unwrap(), recorded);
    let abroad = PostedTransaction {
        foreign: abroad(),
        ..cafe()
    };
    record(&mut store, &statement(key("1234", 4), vec![abroad]));
    assert_eq!(state.open().statements().unwrap().len(), 2);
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
