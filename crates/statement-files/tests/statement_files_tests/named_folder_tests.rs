use std::env::home_dir;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use statementproof_statement_files::{UnusableFolder, find_folder, shorten_home};

#[test]
fn a_folder_is_found_by_its_real_path() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("statements");
    fs::create_dir(&folder).unwrap();
    let link = root.path().join("link");
    symlink(&folder, &link).unwrap();
    let real_path = fs::canonicalize(&folder).unwrap();

    for named in [&folder, &link, &folder.join("../link/.")] {
        assert_eq!(find_folder(named), Ok(real_path.clone()));
    }
}

#[test]
fn a_tilde_stands_for_the_home_folder() {
    let home = home_dir().unwrap();

    assert_eq!(find_folder(Path::new("~")), find_folder(&home));
    assert_eq!(
        find_folder(Path::new("~/no such folder")),
        Err(UnusableFolder::NotFound)
    );
}

#[test]
fn a_folder_is_shown_without_the_name_of_the_home_folder() {
    let home = fs::canonicalize(home_dir().unwrap()).unwrap();

    for (folder, shown) in [
        (home.join("budget/2026"), "~/budget/2026"),
        ("/volume/budget".into(), "/volume/budget"),
    ] {
        assert_eq!(shorten_home(&folder), Path::new(shown));
    }
}

#[test]
fn only_a_full_path_names_a_folder() {
    for named in ["", ".", "statements", "../statements", "~somebody/else"] {
        assert_eq!(
            find_folder(Path::new(named)),
            Err(UnusableFolder::NotAFullPath),
            "{named}"
        );
    }
}

#[test]
fn a_missing_folder_and_a_file_are_not_found() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("march.pdf");
    fs::write(&file, "synthetic").unwrap();

    for named in [&root.path().join("missing"), &file, &file.join("inside")] {
        assert_eq!(find_folder(named), Err(UnusableFolder::NotFound));
    }
}

#[test]
fn a_folder_that_may_not_be_read_is_not_mistaken_for_a_missing_one() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("private");
    fs::create_dir(&folder).unwrap();
    fs::set_permissions(&folder, Permissions::from_mode(0o000)).unwrap();

    let found = find_folder(&folder);

    fs::set_permissions(&folder, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(found, Err(UnusableFolder::Unreadable));
}
