use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use statementproof_local_processor::{create_private_file, write_private_file};

#[test]
fn only_the_owner_can_read_a_private_file() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("key");
    fs::write(&file, "an earlier and longer key").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();

    write_private_file(&file, "a key").unwrap();

    assert_eq!(fs::read_to_string(&file).unwrap(), "a key");
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_file_without_a_folder_is_refused() {
    let folder = tempfile::tempdir().unwrap();

    assert!(write_private_file(&folder.path().join("missing/key"), "a key").is_err());
    assert!(write_private_file(Path::new("/"), "a key").is_err());
}

#[test]
fn a_new_private_file_never_replaces_another_one() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("settings");

    create_private_file(&file, "first").unwrap();

    assert!(create_private_file(&file, "second").is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "first");
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}
