use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use statementproof_application::ExportFormat::{Csv, Ofx};
use statementproof_application::{FileState, StatementHistory};
use statementproof_workspace_store::Retention;

use crate::exports::{FOLDER, export_as};
use crate::state::{State, cafe, key, record, statement};

#[test]
fn only_the_folder_that_was_chosen_last_is_remembered() {
    let state = State::new();
    assert_eq!(state.open().export_folder(), Ok(None));

    for folder in [
        Path::new("/home/Zoë"),
        Path::new(OsStr::from_bytes(b"/\xff")),
    ] {
        state.open().choose_export_folder(folder).unwrap();

        assert_eq!(
            state.open().export_folder(),
            Ok(Some(PathBuf::from(folder)))
        );
    }

    assert_eq!(state.count("export_folder"), 1);
}

#[test]
fn the_choice_ends_with_a_workspace_that_keeps_nothing() {
    let state = State::new();
    let store = state.open_with(Retention::Stateless);

    store.choose_export_folder(Path::new("/exports")).unwrap();

    assert!(store.export_folder().unwrap().is_some());
    let store = state.open_with(Retention::Stateless);
    assert_eq!(store.export_folder(), Ok(None));
}

#[test]
fn every_exported_file_is_known_by_its_name_and_folder() {
    let state = State::new();
    let mut store = state.open();
    assert_eq!(store.exported_files(), Ok(BTreeSet::new()));
    record(&mut store, &statement(key("1234", 3), vec![cafe()]));

    export_as(Ofx, &mut store, 1, &[0]).unwrap();
    export_as(Csv, &mut store, 1, &[0]).unwrap();

    let names = BTreeSet::from(["card-1234.csv".to_owned(), "card-1234.ofx".to_owned()]);
    assert_eq!(store.exported_files(), Ok(names));
    let statements = store.statements().unwrap();
    let files = statements[0].exports.iter().map(|export| {
        assert_eq!(export.state, FileState::NotChecked);
        assert_eq!(export.folder.as_deref(), Some(Path::new(FOLDER)));
        (export.format, export.file_name.as_str())
    });
    let expected = [(Ofx, "card-1234.ofx"), (Csv, "card-1234.csv")];
    assert_eq!(files.collect::<Vec<_>>(), expected);
}
