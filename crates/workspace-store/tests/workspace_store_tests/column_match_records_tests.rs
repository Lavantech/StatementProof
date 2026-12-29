use statementproof_application::StatementField::{Amount, Description, PostingDate};
use statementproof_application::{ColumnMatchStore, StoreProblem};
use statementproof_workspace_store::Retention::Stateless;

use crate::state::State;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_proposed_match_comes_back_for_exactly_the_same_names() {
    let state = State::new();
    let dutch = names(&["Datum", "Tekst", "", "Bedrag"]);
    let proposed = vec![Some(PostingDate), Some(Description), None, Some(Amount)];
    let french = names(&["Libellé", "Solde"]);
    let mut store = state.open();
    store.record_proposed_match(&dutch, &proposed).unwrap();
    store
        .record_proposed_match(&french, &vec![None, None])
        .unwrap();
    drop(store);

    let store = state.open();

    assert_eq!(store.proposed_match(&dutch), Ok(Some(proposed)));
    assert_eq!(store.proposed_match(&french), Ok(Some(vec![None, None])));
    for other in [
        &["Datum", "Tekst", "Bedrag", ""][..],
        &["Datum", "Tekst", ""],
        &["datum", "Tekst", "", "Bedrag"],
        &["Datum,Tekst", "", "Bedrag"],
    ] {
        assert_eq!(store.proposed_match(&names(other)), Ok(None));
    }
}

#[test]
fn a_match_for_the_same_names_is_kept_once() {
    let state = State::new();
    let mut store = state.open();
    let same = names(&["Datum"]);
    store
        .record_proposed_match(&same, &vec![Some(PostingDate)])
        .unwrap();

    assert_eq!(
        store.record_proposed_match(&same, &vec![None]),
        Err(StoreProblem::ChangedMeanwhile)
    );
    assert_eq!(
        store.record_proposed_match(&names(&["A", "B"]), &vec![Some(Amount), Some(Amount)]),
        Err(StoreProblem::ChangedMeanwhile)
    );

    assert_eq!(
        store.proposed_match(&same),
        Ok(Some(vec![Some(PostingDate)]))
    );
    assert_eq!(state.count("ai_column_matches"), 1);
}

#[test]
fn an_unknown_field_is_reported_as_damage() {
    let state = State::new();
    let mut store = state.open();
    let datum = names(&["Datum"]);
    store
        .record_proposed_match(&datum, &vec![Some(PostingDate)])
        .unwrap();
    let raw = state.raw();
    raw.pragma_update(None, "ignore_check_constraints", true)
        .unwrap();
    raw.execute("UPDATE ai_matched_columns SET field = 'sideways'", [])
        .unwrap();

    assert_eq!(store.proposed_match(&datum), Err(StoreProblem::Damaged));
}

#[test]
fn a_match_is_not_written_without_storage() {
    let state = State::new();
    let mut store = state.open_with(Stateless);
    let datum = names(&["Datum"]);

    store.record_proposed_match(&datum, &vec![None]).unwrap();

    assert_eq!(store.proposed_match(&datum), Ok(Some(vec![None])));
    assert!(!state.file().exists());
}
