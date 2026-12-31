use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use statementproof_statement_files::{Workspace, WorkspaceProblem};
use tempfile::TempDir;

struct Owner {
    root: TempDir,
}

impl Owner {
    fn with_folders(folders: &[&str]) -> Self {
        let root = tempfile::tempdir().unwrap();
        for folder in folders {
            fs::create_dir_all(root.path().join(folder)).unwrap();
        }
        Self { root }
    }

    fn path(&self, folder: &str) -> PathBuf {
        self.root.path().join(folder)
    }

    fn real_path(&self, folder: &str) -> PathBuf {
        fs::canonicalize(self.path(folder)).unwrap()
    }
}

fn open(statements: &[&Path], outbox: &Path, state: &Path) -> Result<Workspace, WorkspaceProblem> {
    let statements: Vec<PathBuf> = statements.iter().copied().map(Path::to_path_buf).collect();
    Workspace::open(&statements, outbox, state)
}

#[test]
fn a_workspace_knows_the_real_paths_of_its_folders() {
    let owner = Owner::with_folders(&["cards/old", "out", "state"]);
    let [cards, link, state] = ["cards", "cards-link", "state-link"].map(|name| owner.path(name));
    symlink(&cards, &link).unwrap();
    symlink(owner.path("state"), &state).unwrap();
    let inside = link.join("old");

    let workspace = open(&[&cards, &link, &inside], &owner.path("out"), &state).unwrap();

    assert_eq!(
        *workspace.statements(),
        BTreeSet::from([owner.real_path("cards"), owner.real_path("cards/old")])
    );
    assert_eq!(workspace.state(), owner.real_path("state"));
}

#[test]
fn an_outbox_or_state_folder_never_overlaps_another_folder() {
    let owner = Owner::with_folders(&["cards/inside/deeper", "out", "state"]);
    let [cards, inside, deeper] =
        ["cards", "cards/inside", "cards/inside/deeper"].map(|name| owner.path(name));
    let (out, state) = (owner.path("out"), owner.path("state"));
    let link = owner.path("link");
    symlink(&inside, &link).unwrap();

    for statements in [&cards, &inside, &deeper, &link] {
        for (outbox, state) in [(&inside, &state), (&out, &inside)] {
            assert_eq!(
                open(&[statements], outbox, state).unwrap_err(),
                WorkspaceProblem::FoldersOverlap(statements.clone(), inside.clone())
            );
        }
    }
    for (outbox, state) in [(&out, &out), (&inside, &deeper), (&deeper, &inside)] {
        assert_eq!(
            open(&[], outbox, state).unwrap_err(),
            WorkspaceProblem::FoldersOverlap(outbox.clone(), state.clone())
        );
    }
}

#[test]
fn a_folder_that_cannot_be_opened_is_named() {
    let owner = Owner::with_folders(&["cards", "out", "state"]);
    let [cards, out, state] = ["cards", "out", "state"].map(|name| owner.path(name));
    let missing = owner.path("missing");
    let file = owner.path("file.pdf");
    fs::write(&file, "synthetic").unwrap();

    for folder in [&missing, &file] {
        for opened in [
            open(&[folder], &out, &state),
            open(&[&cards], folder, &state),
            open(&[&cards], &out, folder),
        ] {
            assert_eq!(
                opened.unwrap_err(),
                WorkspaceProblem::FolderUnavailable(folder.clone())
            );
        }
    }
}

#[test]
fn a_workspace_may_read_everything_but_its_outbox_and_state() {
    let owner = Owner::with_folders(&["cards/old", "out/old", "out-old", "state", "new"]);
    let [cards, out, state] = ["cards", "out", "state"].map(|name| owner.path(name));
    let workspace = open(&[&cards], &out, &state).unwrap();

    for folder in ["new", "cards", "cards/old", "out-old"] {
        assert!(workspace.may_read(&owner.real_path(folder)), "{folder}");
    }
    for folder in ["", "out", "out/old", "state"] {
        assert!(!workspace.may_read(&owner.real_path(folder)), "{folder}");
    }
}
