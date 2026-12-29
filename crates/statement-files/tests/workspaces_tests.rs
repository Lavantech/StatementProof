use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use syncengine_application::{FileProblem, StatementFile, StatementSource};
use syncengine_statement_files::{DeclaredFolders, WorkspaceProblem, Workspaces};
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
}

fn folders(statements: &[&Path], outbox: &Path) -> DeclaredFolders {
    DeclaredFolders {
        statements: statements.iter().map(|path| path.to_path_buf()).collect(),
        outbox: outbox.to_path_buf(),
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
fn a_workspace_only_sees_its_own_folders() {
    let owner = Owner::with_folders(&["personal", "business", "out-p", "out-b"]);
    let (personal, business) = (owner.path("personal"), owner.path("business"));
    fs::write(personal.join("mine.csv"), "personal").unwrap();
    fs::write(business.join("work.csv"), "business").unwrap();
    let workspaces = open(&[
        ("personal", folders(&[&personal], &owner.path("out-p"))),
        ("business", folders(&[&business], &owner.path("out-b"))),
    ])
    .unwrap();

    for (name, folder, file) in [
        ("personal", &personal, "mine.csv"),
        ("business", &business, "work.csv"),
    ] {
        let statements = workspaces.get(name).unwrap().statements();
        assert_eq!(
            statements.list().unwrap().files,
            [StatementFile::new(folder.clone(), PathBuf::from(file))]
        );
    }
    let business_file = StatementFile::new(business, PathBuf::from("work.csv"));
    let personal_statements = workspaces.get("personal").unwrap().statements();
    assert_eq!(
        personal_statements.read(&business_file).unwrap_err(),
        FileProblem::UndeclaredFolder
    );
}

#[test]
fn an_undeclared_workspace_does_not_exist() {
    let owner = Owner::with_folders(&["personal", "out"]);
    let personal = folders(&[&owner.path("personal")], &owner.path("out"));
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

    for (first, second) in [
        (&outer, &inner),
        (&inner, &outer),
        (&outer, &outer),
        (&outer, &link),
        (&outer, &detour),
    ] {
        let overlap = WorkspaceProblem::FoldersOverlap(first.clone(), second.clone());
        assert_eq!(
            open(&[("both", folders(&[first, second], &out_a))]).unwrap_err(),
            overlap
        );
        assert_eq!(
            open(&[
                ("business", folders(&[first], &out_a)),
                ("personal", folders(&[second], &out_b)),
            ])
            .unwrap_err(),
            overlap
        );
    }
    let similar_name = owner.path("statements-old");
    assert!(open(&[("both", folders(&[&outer, &similar_name], &out_a))]).is_ok());
}

#[test]
fn an_outbox_is_never_shared_or_inside_a_statement_folder() {
    let owner = Owner::with_folders(&["personal/out", "business", "out"]);
    let (personal, business) = (owner.path("personal"), owner.path("business"));
    let (inside, shared) = (personal.join("out"), owner.path("out"));

    assert_eq!(
        open(&[("personal", folders(&[&personal], &inside))]).unwrap_err(),
        WorkspaceProblem::FoldersOverlap(personal.clone(), inside)
    );
    assert_eq!(
        open(&[
            ("business", folders(&[&business], &shared)),
            ("personal", folders(&[&personal], &shared)),
        ])
        .unwrap_err(),
        WorkspaceProblem::FoldersOverlap(shared.clone(), shared)
    );
}

#[test]
fn a_folder_that_cannot_be_opened_is_named() {
    let owner = Owner::with_folders(&["personal", "out"]);
    let missing = owner.path("missing");
    let file = owner.path("file.csv");
    fs::write(&file, "synthetic").unwrap();

    for folder in [missing, file] {
        let unavailable = WorkspaceProblem::FolderUnavailable(folder.clone());
        assert_eq!(
            open(&[("a", folders(&[&folder], &owner.path("out")))]).unwrap_err(),
            unavailable
        );
        assert_eq!(
            open(&[("a", folders(&[&owner.path("personal")], &folder))]).unwrap_err(),
            unavailable
        );
    }
}
