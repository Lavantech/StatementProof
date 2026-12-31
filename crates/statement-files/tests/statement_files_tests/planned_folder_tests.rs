use std::env::home_dir;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use statementproof_statement_files::{PlannedFolder, UnusableFolder, plan_folder};
use tempfile::TempDir;

fn root() -> (TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let real_path = fs::canonicalize(root.path()).unwrap();
    (root, real_path)
}

#[test]
fn a_folder_that_exists_is_planned_by_its_real_path() {
    let (_root, folder) = root();
    let link = folder.join("link");
    symlink(&folder, &link).unwrap();

    for named in [&folder, &link, &link.join("link/.")] {
        let planned = plan_folder(named).unwrap();
        assert_eq!(planned.real_path.as_os_str(), folder.as_os_str());
        assert!(planned.exists);
    }
}

#[test]
fn a_missing_folder_is_planned_and_not_created() {
    let (_root, folder) = root();
    let link = folder.join("link");
    symlink(&folder, &link).unwrap();

    let planned = plan_folder(&link.join("budget/2026"));

    let real_path = folder.join("budget/2026");
    let exists = false;
    assert_eq!(planned, Ok(PlannedFolder { real_path, exists }));
    assert!(!folder.join("budget").exists());
}

#[test]
fn a_tilde_stands_for_the_home_folder() {
    let home = fs::canonicalize(home_dir().unwrap()).unwrap();

    let planned = plan_folder(Path::new("~/no such folder")).unwrap();

    assert_eq!(planned.real_path, home.join("no such folder"));
}

#[test]
fn a_folder_that_can_never_exist_is_refused() {
    let (_root, folder) = root();
    let file = folder.join("file");
    fs::write(&file, "").unwrap();

    for named in ["", "budget", "./budget", "~somebody/budget"] {
        assert_eq!(
            plan_folder(Path::new(named)),
            Err(UnusableFolder::NotAFullPath)
        );
    }
    for named in [
        &file,
        &file.join("budget"),
        &folder.join("missing/../budget"),
    ] {
        assert_eq!(plan_folder(named), Err(UnusableFolder::Unwritable));
    }
}
