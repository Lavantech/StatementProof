use std::collections::BTreeMap;

use statementproof_application::{
    CategoryStore, ItemResult, JobStore, PostedTransaction, StatementRevision, StoreProblem,
};
use statementproof_domain::Category;
use statementproof_workspace_store::{Retention, WorkspaceStore};

use crate::correction::correction;
use crate::exports::export;
use crate::state::{State, cafe, finish, key, record, refund, sources, statement};

fn revision(revision: u32) -> StatementRevision {
    StatementRevision {
        key: key("1234", 3),
        revision,
    }
}

fn category(name: &str) -> Category {
    Category::new(name).unwrap()
}

fn set(
    store: &mut WorkspaceStore,
    statement: &StatementRevision,
    categories: &[(usize, Option<&str>)],
) -> Result<(), StoreProblem> {
    let categories = categories
        .iter()
        .map(|(position, name)| (*position, name.map(category)))
        .collect();
    store.set_categories(statement, &categories)
}

fn recorded() -> State {
    let state = State::new();
    record(
        &mut state.open(),
        &statement(key("1234", 3), vec![cafe(), refund()]),
    );
    state
}

fn correct_the_refund(store: &mut WorkspaceStore) {
    let renamed = PostedTransaction {
        description: "SYNTHETIC REFUND NORTH".to_owned(),
        ..refund()
    };
    let corrected = statement(key("1234", 3), vec![cafe(), renamed]);
    let job = store.start_job(&[sources(2)]).unwrap();
    store
        .finish_item(&job, 0, &correction(corrected, &[1]))
        .unwrap();
}

#[test]
fn a_category_can_be_set_changed_and_removed() {
    let state = recorded();
    let mut store = state.open();
    assert_eq!(store.categories(&revision(1)), Ok(BTreeMap::new()));

    set(
        &mut store,
        &revision(1),
        &[(0, Some("Food")), (1, Some("Gifts"))],
    )
    .unwrap();
    set(&mut store, &revision(1), &[(0, Some("Fun")), (1, None)]).unwrap();

    assert_eq!(
        state.open().categories(&revision(1)),
        Ok(BTreeMap::from([(0, category("Fun"))]))
    );
}

#[test]
fn a_corrected_transaction_loses_its_category() {
    let state = recorded();
    let mut store = state.open();
    set(
        &mut store,
        &revision(1),
        &[(0, Some("Food")), (1, Some("Gifts"))],
    )
    .unwrap();

    correct_the_refund(&mut store);

    assert_eq!(
        store.categories(&revision(2)),
        Ok(BTreeMap::from([(0, category("Food"))]))
    );
    set(&mut store, &revision(2), &[(0, None)]).unwrap();
    assert_eq!(store.categories(&revision(2)), Ok(BTreeMap::new()));
}

#[test]
fn an_outdated_revision_changes_nothing() {
    let state = recorded();
    let mut store = state.open();
    correct_the_refund(&mut store);

    assert_eq!(
        set(&mut store, &revision(1), &[(0, Some("Food"))]),
        Err(StoreProblem::ChangedMeanwhile)
    );

    assert_eq!(store.categories(&revision(2)), Ok(BTreeMap::new()));
}

#[test]
fn one_unknown_transaction_refuses_the_whole_change() {
    let state = recorded();
    let mut store = state.open();

    assert_eq!(
        set(
            &mut store,
            &revision(1),
            &[(0, Some("Food")), (2, Some("Food"))]
        ),
        Err(StoreProblem::ChangedMeanwhile)
    );

    assert_eq!(store.categories(&revision(1)), Ok(BTreeMap::new()));
}

#[test]
fn categories_belong_to_one_statement() {
    let state = recorded();
    let mut store = state.open();
    let april = statement(key("1234", 4), vec![]);
    finish(&mut store, &ItemResult::New(april)).unwrap();
    let april = StatementRevision {
        key: key("1234", 4),
        revision: 1,
    };

    set(&mut store, &revision(1), &[(0, Some("Food"))]).unwrap();

    assert_eq!(store.categories(&april), Ok(BTreeMap::new()));
    assert!(set(&mut store, &april, &[(0, Some("Food"))]).is_err());
}

#[test]
fn a_category_is_forgotten_with_the_details() {
    let state = recorded();
    let mut store = state.open();
    set(&mut store, &revision(1), &[(0, Some("Food"))]).unwrap();
    export(&mut store, 1, &[0, 1]).unwrap();
    assert_eq!(state.count("transaction_categories"), 1);

    state.open_with(Retention::Hybrid {
        days_after_export: 0,
    });

    assert_eq!(state.count("transaction_categories"), 0);
}
