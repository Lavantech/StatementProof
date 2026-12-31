use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use statementproof_statement_files::{DeclaredFolders, WorkspaceProblem, Workspaces};
use tempfile::TempDir;

struct Owner {
    root: TempDir,
}

impl Owner {
    fn with_folders(folders: &[&str]) -> Self {
        let root = tempfile::tempdir().unwrap();
        for folder in folders.iter().chain(&["state-a", "state-b"]) {
            fs::create_dir_all(root.path().join(folder)).unwrap();
        }
        Self { root }
    }

    fn path(&self, folder: &str) -> PathBuf {
        self.root.path().join(folder)
    }
}

fn folders(statements: &[&Path], outbox: &Path, state: &Path) -> DeclaredFolders {
    DeclaredFolders {
        statements: statements.iter().map(|path| path.to_path_buf()).collect(),
        outbox: outbox.to_path_buf(),
        state: state.to_path_buf(),
    }
}

fn open(workspaces: &[(&str, DeclaredFolders)]) -> Result<Workspaces, WorkspaceProblem> {
    let declared: BTreeMap<String, DeclaredFolders> = workspaces
        .iter()
        .map(|(name, folders)| ((*name).to_owned(), folders.clone()))
        .collect();
    Workspaces::open(&declared)
}

#[test]
fn a_workspace_only_knows_its_own_statement_folders() {
    let owner = Owner::with_folders(&["personal", "business", "out-p", "out-b"]);
    let (personal, business) = (owner.path("personal"), owner.path("business"));
    let workspaces = open(&[
        (
            "personal",
            folders(&[&personal], &owner.path("out-p"), &owner.path("state-a")),
        ),
        (
            "business",
            folders(&[&business], &owner.path("out-b"), &owner.path("state-b")),
        ),
    ])
    .unwrap();

    for (name, folder) in [("personal", &personal), ("business", &business)] {
        let real_path = fs::canonicalize(folder).unwrap();
        assert_eq!(
            *workspaces.get(name).unwrap().statements(),
            BTreeSet::from([real_path])
        );
    }
    let names: Vec<String> = workspaces.into_workspaces().into_keys().collect();
    assert_eq!(names, ["business", "personal"]);
}

#[test]
fn an_undeclared_workspace_does_not_exist() {
    let owner = Owner::with_folders(&["personal", "out"]);
    let personal = folders(
        &[&owner.path("personal")],
        &owner.path("out"),
        &owner.path("state-a"),
    );
    let workspaces = open(&[("personal", personal)]).unwrap();

    assert!(workspaces.get("business").is_none());
}

#[test]
fn statement_folders_that_overlap_are_refused() {
    let owner = Owner::with_folders(&["statements/business", "statements-old", "out-a", "out-b"]);
    let outer = owner.path("statements");
    let inner = outer.join("business");
    let link = owner.path("link");
    symlink(&inner, &link).unwrap();
    let detour = outer.join("business/../../statements");
    let (out_a, out_b) = (owner.path("out-a"), owner.path("out-b"));
    let (state_a, state_b) = (owner.path("state-a"), owner.path("state-b"));

    for (first, second) in [
        (&outer, &inner),
        (&inner, &outer),
        (&outer, &outer),
        (&outer, &link),
        (&outer, &detour),
    ] {
        let overlap = WorkspaceProblem::FoldersOverlap(first.clone(), second.clone());
        assert_eq!(
            open(&[("both", folders(&[first, second], &out_a, &state_a))]).unwrap_err(),
            overlap
        );
        assert_eq!(
            open(&[
                ("business", folders(&[first], &out_a, &state_a)),
                ("personal", folders(&[second], &out_b, &state_b)),
            ])
            .unwrap_err(),
            overlap
        );
    }
    let similar_name = owner.path("statements-old");
    assert!(open(&[("both", folders(&[&outer, &similar_name], &out_a, &state_a))]).is_ok());
}

#[test]
fn an_outbox_or_state_folder_is_never_shared_or_inside_a_statement_folder() {
    let owner = Owner::with_folders(&["personal/inside", "business", "out", "shared"]);
    let (personal, business) = (owner.path("personal"), owner.path("business"));
    let (inside, shared) = (personal.join("inside"), owner.path("shared"));
    let (out, state) = (owner.path("out"), owner.path("state-a"));

    for personal_folders in [
        folders(&[&personal], &inside, &state),
        folders(&[&personal], &out, &inside),
    ] {
        assert_eq!(
            open(&[("personal", personal_folders)]).unwrap_err(),
            WorkspaceProblem::FoldersOverlap(personal.clone(), inside.clone())
        );
    }
    for (business_folders, personal_folders) in [
        (
            folders(&[&business], &shared, &state),
            folders(&[&personal], &shared, &owner.path("state-b")),
        ),
        (
            folders(&[&business], &out, &shared),
            folders(&[&personal], &shared, &state),
        ),
    ] {
        assert_eq!(
            open(&[
                ("business", business_folders),
                ("personal", personal_folders)
            ])
            .unwrap_err(),
            WorkspaceProblem::FoldersOverlap(shared.clone(), shared.clone())
        );
    }
}

#[test]
fn a_workspace_knows_where_its_state_is_kept() {
    let owner = Owner::with_folders(&["personal", "out"]);
    let link = owner.path("link");
    symlink(owner.path("state-a"), &link).unwrap();
    let personal = folders(&[&owner.path("personal")], &owner.path("out"), &link);

    let workspaces = open(&[("personal", personal)]).unwrap();

    assert_eq!(
        workspaces.get("personal").unwrap().state(),
        fs::canonicalize(owner.path("state-a")).unwrap()
    );
}

#[test]
fn a_folder_that_cannot_be_opened_is_named() {
    let owner = Owner::with_folders(&["personal", "out"]);
    let (personal, out, state) = (
        owner.path("personal"),
        owner.path("out"),
        owner.path("state-a"),
    );
    let missing = owner.path("missing");
    let file = owner.path("file.pdf");
    fs::write(&file, "synthetic").unwrap();

    for folder in [&missing, &file] {
        for declared in [
            folders(&[folder], &out, &state),
            folders(&[&personal], folder, &state),
            folders(&[&personal], &out, folder),
        ] {
            assert_eq!(
                open(&[("a", declared)]).unwrap_err(),
                WorkspaceProblem::FolderUnavailable(folder.clone())
            );
        }
    }
}

#[test]
fn a_workspace_may_use_only_what_nothing_else_uses() {
    let owner = Owner::with_folders(&["personal/old", "business/old", "out/old", "new"]);
    let (personal, business) = (owner.path("personal"), owner.path("business"));
    fs::create_dir(owner.path("out-b")).unwrap();
    let workspaces = open(&[
        (
            "personal",
            folders(&[&personal], &owner.path("out"), &owner.path("state-a")),
        ),
        (
            "business",
            folders(&[&business], &owner.path("out-b"), &owner.path("state-b")),
        ),
    ])
    .unwrap();
    let may_use = |folder: &str| {
        let real_path = fs::canonicalize(owner.path(folder)).unwrap();
        workspaces.get("personal").unwrap().may_use(&real_path)
    };

    for folder in ["new", "personal", "personal/old"] {
        assert!(may_use(folder), "{folder}");
    }
    for folder in [
        "",
        "out",
        "out/old",
        "state-a",
        "business",
        "business/old",
        "out-b",
        "state-b",
    ] {
        assert!(!may_use(folder), "{folder}");
    }
}
