use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use statementproof_application::{
    ItemResult, ProposalStore, ProposedPages, ProposedTransaction, StatementHistory, StoreProblem,
};
use statementproof_domain::{ForeignDetails, TransactionKind};
use statementproof_workspace_store::Retention::{Hybrid, Stateless};

use crate::exports::export;
use crate::state::{State, abroad, cafe, key, pdf, record, statement};

pub(crate) fn purchase() -> ProposedTransaction {
    ProposedTransaction {
        category: None,
        first_line: 4,
        last_line: 5,
        transaction_date: Some("Mar 4".to_owned()),
        posting_date: Some("Mar 5".to_owned()),
        description: "SYNTHETIC CAFÉ 'NORTH'".to_owned(),
        amount: "$4.50".to_owned(),
        kind: TransactionKind::Purchase,
        foreign: ForeignDetails::default(),
    }
}

fn detailed_purchase() -> ProposedTransaction {
    ProposedTransaction {
        kind: TransactionKind::CashAdvance,
        category: Some("TRAVEL 'FAR'".to_owned()),
        foreign: abroad(),
        ..purchase()
    }
}

fn payment() -> ProposedTransaction {
    ProposedTransaction {
        category: None,
        first_line: 6,
        last_line: 6,
        transaction_date: None,
        posting_date: None,
        description: "SYNTHETIC PAYMENT".to_owned(),
        amount: "$1.00".to_owned(),
        kind: TransactionKind::Payment,
        foreign: ForeignDetails::default(),
    }
}

#[test]
fn proposals_come_back_as_they_were_kept_for_each_page() {
    let state = State::new();
    let mut store = state.open();
    store
        .record_proposals(&pdf(1), 3, &[detailed_purchase(), payment()])
        .unwrap();
    store.record_proposals(&pdf(1), 4, &[]).unwrap();
    store.record_proposals(&pdf(2), 1, &[payment()]).unwrap();
    drop(store);

    let store = state.open();

    assert_eq!(
        store.proposals(&pdf(1)).unwrap(),
        ProposedPages::from([(3, vec![detailed_purchase(), payment()]), (4, Vec::new())])
    );
    assert_eq!(
        store.proposals(&pdf(2)).unwrap(),
        ProposedPages::from([(1, vec![payment()])])
    );
    assert_eq!(store.proposals(&pdf(3)).unwrap(), ProposedPages::new());
    assert_eq!(store.pages_read(&pdf(1)).unwrap(), BTreeSet::from([3, 4]));
    assert_eq!(store.pages_read(&pdf(2)).unwrap(), BTreeSet::from([1]));
    assert_eq!(store.pages_read(&pdf(3)).unwrap(), BTreeSet::new());
}

#[test]
fn a_page_is_only_kept_once() {
    let state = State::new();
    let mut store = state.open();
    store.record_proposals(&pdf(1), 1, &[purchase()]).unwrap();

    assert_eq!(
        store.record_proposals(&pdf(1), 1, &[payment()]),
        Err(StoreProblem::ChangedMeanwhile)
    );

    assert_eq!(
        store.proposals(&pdf(1)).unwrap(),
        ProposedPages::from([(1, vec![purchase()])])
    );
}

#[test]
fn discarding_removes_every_page_of_one_pdf() {
    let state = State::new();
    let mut store = state.open();
    for page in [1, 2] {
        store
            .record_proposals(&pdf(1), page, &[purchase()])
            .unwrap();
    }
    store.record_proposals(&pdf(2), 1, &[payment()]).unwrap();

    store.discard_proposals(&pdf(1)).unwrap();

    assert_eq!(store.proposals(&pdf(1)).unwrap(), ProposedPages::new());
    assert_eq!(store.proposals(&pdf(2)).unwrap().len(), 1);
    assert_eq!(state.count("ai_proposals"), 1);
}

#[test]
fn an_unknown_kind_is_reported_as_damage() {
    let state = State::new();
    let mut store = state.open();
    store.record_proposals(&pdf(1), 1, &[purchase()]).unwrap();
    let raw = state.raw();
    raw.pragma_update(None, "ignore_check_constraints", true)
        .unwrap();
    raw.execute("UPDATE ai_proposals SET kind = 'sideways'", [])
        .unwrap();

    assert_eq!(store.proposals(&pdf(1)), Err(StoreProblem::Damaged));
}

#[test]
fn proposals_are_forgotten_with_the_details_of_their_statement() {
    let state = State::new();
    let mut store = state.open();
    for (number, proposal) in [(1, purchase()), (2, purchase()), (9, payment())] {
        store
            .record_proposals(&pdf(number), 1, &[proposal])
            .unwrap();
    }
    record(&mut store, &statement(key("1234", 3), vec![cafe()]));
    let from_another_pdf = ItemResult::Unchanged(key("1234", 3));
    store.record_result(&pdf(2), &from_another_pdf).unwrap();
    let kept = |store: &dyn ProposalStore| {
        [pdf(1), pdf(2), pdf(9)].map(|pdf| store.proposals(&pdf).unwrap().len())
    };
    let right_after_export = Hybrid {
        days_after_export: 0,
    };
    assert_eq!(kept(&state.open_with(right_after_export)), [1, 1, 1]);
    assert_eq!(
        store.recorded_pdfs().unwrap(),
        BTreeMap::from([(pdf(1), key("1234", 3)), (pdf(2), key("1234", 3))])
    );

    export(&mut store, 1, &[0]).unwrap();

    assert_eq!(kept(&state.open_with(right_after_export)), [0, 0, 1]);
    assert_eq!(store.recorded_pdfs().unwrap(), BTreeMap::new());
    let file = fs::read(state.file()).unwrap();
    let amount = b"$4.50";
    assert!(!file.windows(amount.len()).any(|part| part == amount));
}

#[test]
fn nothing_is_written_without_storage() {
    let state = State::new();
    let mut store = state.open_with(Stateless);

    store.record_proposals(&pdf(1), 1, &[purchase()]).unwrap();

    assert_eq!(store.proposals(&pdf(1)).unwrap().len(), 1);
    assert!(!state.file().exists());
}
