use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;

use statementproof_statement_files::SavedFiles;

#[test]
fn a_file_is_gone_with_its_name_or_its_folder() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("exports");
    fs::create_dir(&folder).unwrap();
    for name in ["march.ofx", "april.ofx"] {
        fs::write(folder.join(name), name).unwrap();
    }
    fs::rename(folder.join("april.ofx"), root.path().join("april.ofx")).unwrap();
    let mut saved = SavedFiles::default();

    assert!(!saved.is_gone(&folder, "march.ofx"));
    assert!(saved.is_gone(&folder, "april.ofx"));
    assert!(!saved.is_gone(root.path(), "april.ofx"));
    for folder in [root.path().join("deleted"), folder.join("march.ofx")] {
        assert!(saved.is_gone(&folder, "march.ofx"), "{folder:?}");
    }
}

#[test]
fn a_folder_that_may_not_be_read_keeps_its_files() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("private");
    fs::create_dir(&folder).unwrap();
    fs::set_permissions(&folder, Permissions::from_mode(0o000)).unwrap();

    let is_gone = SavedFiles::default().is_gone(&folder, "march.ofx");

    fs::set_permissions(&folder, Permissions::from_mode(0o700)).unwrap();
    assert!(!is_gone);
}
