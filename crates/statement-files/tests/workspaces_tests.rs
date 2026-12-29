use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use syncengine_application::{FileProblem, StatementFile, StatementSource};
use syncengine_statement_files::{WorkspaceProblem, Workspaces};
use tempfile::TempDir;

fn owner_folder(subfolders: &[&str]) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    for subfolder in subfolders {
        fs::create_dir_all(root.path().join(subfolder)).unwrap();
    }
    root
}

fn open(declared: &[(&str, &Path)]) -> Result<Workspaces, WorkspaceProblem> {
    let mut folders: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for (workspace, folder) in declared {
        folders
            .entry((*workspace).to_owned())
            .or_default()
            .push(folder.to_path_buf());
    }
    Workspaces::open(&folders)
}

#[test]
fn a_workspace_only_sees_its_own_folders() {
    let root = owner_folder(&["personal", "business"]);
    let (personal, business) = (root.path().join("personal"), root.path().join("business"));
    fs::write(personal.join("mine.csv"), "personal").unwrap();
    fs::write(business.join("work.csv"), "business").unwrap();
    let workspaces = open(&[("personal", &personal), ("business", &business)]).unwrap();

    for (name, folder, file) in [
        ("personal", &personal, "mine.csv"),
        ("business", &business, "work.csv"),
    ] {
        assert_eq!(
            workspaces.get(name).unwrap().list().unwrap().files,
            [StatementFile::new(folder.clone(), PathBuf::from(file))]
        );
    }
    let business_file = StatementFile::new(business, PathBuf::from("work.csv"));
    let personal_workspace = workspaces.get("personal").unwrap();
    assert_eq!(
        personal_workspace.read(&business_file).unwrap_err(),
        FileProblem::UndeclaredFolder
    );
}

#[test]
fn an_undeclared_workspace_does_not_exist() {
    let root = owner_folder(&["personal"]);
    let workspaces = open(&[("personal", &root.path().join("personal"))]).unwrap();

    assert!(workspaces.get("business").is_none());
}

#[test]
fn folders_that_overlap_are_refused() {
    let root = owner_folder(&["statements/business", "statements-old"]);
    let outer = root.path().join("statements");
    let inner = outer.join("business");
    let link = root.path().join("link");
    symlink(&inner, &link).unwrap();
    let detour = outer.join("business/../../statements");

    for (first, second) in [
        (&outer, &inner),
        (&inner, &outer),
        (&outer, &outer),
        (&outer, &link),
        (&outer, &detour),
    ] {
        for second_workspace in ["personal", "business"] {
            let problem = open(&[("business", first), (second_workspace, second)]).unwrap_err();
            assert_eq!(
                problem,
                WorkspaceProblem::FoldersOverlap(first.clone(), second.clone())
            );
        }
    }
    let similar_name = root.path().join("statements-old");
    assert!(open(&[("business", &outer), ("personal", &similar_name)]).is_ok());
}

#[test]
fn a_folder_that_cannot_be_opened_is_named() {
    let root = owner_folder(&[]);
    let missing = root.path().join("missing");
    let file = root.path().join("file.csv");
    fs::write(&file, "synthetic").unwrap();

    for folder in [missing, file] {
        assert_eq!(
            open(&[("personal", &folder)]).unwrap_err(),
            WorkspaceProblem::FolderUnavailable(folder)
        );
    }
}
