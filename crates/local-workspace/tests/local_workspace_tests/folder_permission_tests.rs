use std::fs;
use std::path::{Path, PathBuf};

use statementproof_local_workspace::{
    Configuration, FolderProblem, LocalWorkspace, UnusableFolder,
};

use crate::bank_files::BankFiles;
use crate::synthetic_statement::pdf_of;

fn open(settings: &str) -> LocalWorkspace {
    LocalWorkspace::open(Configuration::parse(settings).unwrap()).unwrap()
}

fn permit(workspace: &LocalWorkspace, folder: &Path) {
    let folder = workspace.find_folder(folder).unwrap();
    workspace.permit(&folder.real_path).unwrap();
}

fn statements_in(
    workspace: &LocalWorkspace,
    folder: Option<&Path>,
) -> Result<usize, FolderProblem> {
    let workspace = workspace.within(folder)?;
    Ok(workspace.take_in().unwrap().statements.len())
}

fn with_two_folders() -> (BankFiles, PathBuf, PathBuf) {
    let files = BankFiles::new();
    let (first, second) = (files.folder("first"), files.folder("second"));
    fs::create_dir_all(first.join("2026")).unwrap();
    fs::create_dir(&second).unwrap();
    for (month, folder) in [&first.join("2026"), &second, &second]
        .into_iter()
        .enumerate()
    {
        fs::write(folder.join(format!("{month}.pdf")), pdf_of(month)).unwrap();
    }
    (files, first, second)
}

#[test]
fn only_a_permitted_folder_is_read() {
    let (files, first, second) = with_two_folders();
    let settings = files.without_statements("");
    let workspace = open(&settings);
    assert_eq!(
        statements_in(&workspace, None),
        Err(FolderProblem::NonePermitted)
    );
    assert_eq!(
        statements_in(&workspace, Some(&first)),
        Err(FolderProblem::NotPermitted)
    );
    assert!(!workspace.find_folder(&first).unwrap().is_permitted);

    permit(&workspace, &first);

    assert!(workspace.find_folder(&first).unwrap().is_permitted);
    assert_eq!(statements_in(&workspace, Some(&first)), Ok(1));
    assert_eq!(statements_in(&workspace, None), Ok(1));
    assert_eq!(statements_in(&workspace, Some(&first.join("2026"))), Ok(1));
    for other in [second.as_path(), first.parent().unwrap()] {
        assert_eq!(
            statements_in(&workspace, Some(other)),
            Err(FolderProblem::NotPermitted)
        );
    }
    assert_eq!(statements_in(&open(&settings), Some(&first)), Ok(1));
}

#[test]
fn a_named_folder_is_read_alone_and_all_of_them_together_without_a_name() {
    let (files, first, second) = with_two_folders();
    let workspace = open(&files.without_statements(""));
    permit(&workspace, &first);
    permit(&workspace, &second);

    assert_eq!(statements_in(&workspace, Some(&second)), Ok(2));
    assert_eq!(statements_in(&workspace, None), Ok(3));
}

#[test]
fn a_permission_that_was_taken_back_ends_at_once() {
    let (files, first, _) = with_two_folders();
    let workspace = open(&files.without_statements(""));
    permit(&workspace, &first);
    let another = open(&files.without_statements(""));
    let real_path = fs::canonicalize(&first).unwrap();

    assert_eq!(another.take_back_permission(&real_path), Ok(true));

    assert_eq!(
        statements_in(&workspace, Some(&first)),
        Err(FolderProblem::NotPermitted)
    );
    assert!(workspace.permissions().unwrap().is_empty());
}

#[test]
fn a_folder_in_the_configuration_needs_no_permission() {
    let files = BankFiles::new();
    files.add_month(0);
    let workspace = open(&files.settings(""));
    let statements = files.folder("statements");

    assert!(workspace.find_folder(&statements).unwrap().is_permitted);
    assert_eq!(statements_in(&workspace, Some(&statements)), Ok(1));
    assert!(workspace.permissions().unwrap().is_empty());
}

#[test]
fn a_folder_that_the_program_uses_itself_is_in_the_way() {
    let (files, first, _) = with_two_folders();
    let workspace = open(&files.without_statements(""));

    for folder in ["state", ""] {
        assert_eq!(
            workspace.find_folder(&files.folder(folder)),
            Err(FolderProblem::InTheWay),
            "{folder}"
        );
    }
    assert!(workspace.find_folder(&first).is_ok());
}

#[test]
fn a_permission_ends_when_the_database_moves_into_the_folder() {
    let (files, first, _) = with_two_folders();
    let workspace = open(&files.without_statements(""));
    permit(&workspace, &first);
    drop(workspace);

    let settings = files.without_statements("");
    let state = files.folder("state");
    let inside = first.join("2026/state");
    fs::rename(&state, &inside).unwrap();
    let workspace = open(&settings.replace(&format!("{state:?}"), &format!("{inside:?}")));

    assert_eq!(workspace.permissions().unwrap().len(), 1);
    assert_eq!(
        statements_in(&workspace, Some(&first)),
        Err(FolderProblem::NotPermitted)
    );
    assert_eq!(workspace.find_folder(&first), Err(FolderProblem::InTheWay));
}

#[test]
fn a_folder_that_cannot_be_used_is_told_apart() {
    let files = BankFiles::new();
    let workspace = open(&files.settings(""));

    for (folder, problem) in [
        (Path::new("statements"), UnusableFolder::NotAFullPath),
        (&files.folder("missing"), UnusableFolder::NotFound),
    ] {
        let problem = FolderProblem::Unusable(problem);
        assert_eq!(workspace.find_folder(folder), Err(problem));
        assert_eq!(statements_in(&workspace, Some(folder)), Err(problem));
    }
}
