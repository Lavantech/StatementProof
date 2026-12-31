use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use statementproof_workspace_store::Retention;

use crate::state::State;

fn folders(paths: &[&Path]) -> BTreeSet<PathBuf> {
    paths.iter().map(|path| path.to_path_buf()).collect()
}

#[test]
fn a_permission_is_remembered_until_it_is_taken_back() {
    let state = State::new();
    let (first, second) = (Path::new("/home/Zoë/statements"), Path::new("/home/Zoë"));
    let store = state.open();
    assert_eq!(store.permitted_folders(), Ok(BTreeSet::new()));
    for folder in [first, second, first] {
        store.permit_folder(folder).unwrap();
    }
    drop(store);

    let store = state.open();

    assert_eq!(store.permitted_folders(), Ok(folders(&[first, second])));
    assert_eq!(store.forget_folder(second), Ok(true));
    assert_eq!(store.forget_folder(second), Ok(false));
    assert_eq!(state.open().permitted_folders(), Ok(folders(&[first])));
}

#[test]
fn a_folder_whose_name_is_not_text_is_remembered_exactly() {
    let state = State::new();
    let folder = Path::new(OsStr::from_bytes(b"/home/\xff"));

    state.open().permit_folder(folder).unwrap();

    assert_eq!(state.open().permitted_folders(), Ok(folders(&[folder])));
}

#[test]
fn a_permission_ends_with_a_workspace_that_keeps_nothing() {
    let state = State::new();
    let store = state.open_with(Retention::Stateless);

    store.permit_folder(Path::new("/statements")).unwrap();

    assert_eq!(store.permitted_folders().unwrap().len(), 1);
    let store = state.open_with(Retention::Stateless);
    assert_eq!(store.permitted_folders(), Ok(BTreeSet::new()));
}
