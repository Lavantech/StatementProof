use std::fs;
use std::path::{Path, PathBuf};

use statementproof_local_processor::{
    Configuration, FolderProblem, LocalProcessor, LocalWorkspace, UnusableFolder,
};

use crate::bank_files::BankFiles;
use crate::without_statements::without_statements;

fn open(settings: &str) -> LocalProcessor {
    LocalProcessor::open(&Configuration::parse(settings).unwrap()).unwrap()
}

fn home(processor: &LocalProcessor) -> &LocalWorkspace {
    &processor.workspaces()["home"]
}

fn permit(processor: &LocalProcessor, folder: &Path) {
    let folder = processor.find_folder("home", folder).unwrap();
    home(processor).permit(&folder.real_path).unwrap();
}

fn statements_in(
    workspace: &LocalWorkspace,
    folder: Option<&Path>,
) -> Result<usize, FolderProblem> {
    let workspace = workspace.within(folder)?;
    Ok(workspace.take_in().unwrap().statements.len())
}

fn with_two_folders() -> (BankFiles, PathBuf, PathBuf) {
    let files = BankFiles::new(&["home", "first/2026", "second"]);
    files.add_month("first/2026", 0);
    files.add_month("second", 1);
    files.add_month("second", 2);
    let (first, second) = (files.folder("first", ""), files.folder("second", ""));
    (files, first, second)
}

#[test]
fn only_a_permitted_folder_is_read() {
    let (files, first, second) = with_two_folders();
    let settings = without_statements(&files, "home");
    let processor = open(&settings);
    let workspace = home(&processor);
    assert_eq!(
        statements_in(workspace, None),
        Err(FolderProblem::NonePermitted)
    );
    assert_eq!(
        statements_in(workspace, Some(&first)),
        Err(FolderProblem::NotPermitted)
    );
    assert!(!processor.find_folder("home", &first).unwrap().is_permitted);

    permit(&processor, &first);

    assert!(processor.find_folder("home", &first).unwrap().is_permitted);
    assert_eq!(statements_in(workspace, Some(&first)), Ok(1));
    assert_eq!(statements_in(workspace, None), Ok(1));
    assert_eq!(statements_in(workspace, Some(&first.join("2026"))), Ok(1));
    for other in [second.as_path(), first.parent().unwrap()] {
        assert_eq!(
            statements_in(workspace, Some(other)),
            Err(FolderProblem::NotPermitted)
        );
    }
    assert_eq!(statements_in(home(&open(&settings)), Some(&first)), Ok(1));
}

#[test]
fn a_named_folder_is_read_alone_and_all_of_them_together_without_a_name() {
    let (files, first, second) = with_two_folders();
    let processor = open(&without_statements(&files, "home"));
    permit(&processor, &first);
    permit(&processor, &second);

    assert_eq!(statements_in(home(&processor), Some(&second)), Ok(2));
    assert_eq!(statements_in(home(&processor), None), Ok(3));
}

#[test]
fn a_permission_that_was_taken_back_ends_at_once() {
    let (files, first, _) = with_two_folders();
    let processor = open(&without_statements(&files, "home"));
    permit(&processor, &first);
    let another = open(&without_statements(&files, "home"));
    let real_path = fs::canonicalize(&first).unwrap();

    assert_eq!(home(&another).take_back_permission(&real_path), Ok(true));

    assert_eq!(
        statements_in(home(&processor), Some(&first)),
        Err(FolderProblem::NotPermitted)
    );
    assert!(home(&processor).permissions().unwrap().is_empty());
}

#[test]
fn a_folder_in_the_configuration_needs_no_permission() {
    let files = BankFiles::new(&["home"]);
    files.add_month("home", 0);
    let processor = open(&files.settings("home", ""));
    let statements = files.folder("home", "statements");

    assert!(
        processor
            .find_folder("home", &statements)
            .unwrap()
            .is_permitted
    );
    assert_eq!(statements_in(home(&processor), Some(&statements)), Ok(1));
    assert!(home(&processor).permissions().unwrap().is_empty());
}

#[test]
fn a_folder_that_something_else_uses_is_in_the_way() {
    let files = BankFiles::new(&["home", "business", "first/2026"]);
    let both = without_statements(&files, "home") + &files.settings("business", "");
    let processor = open(&both);
    let first = files.folder("first", "");
    let elsewhere = processor.find_folder("business", &first).unwrap();
    processor.workspaces()["business"]
        .permit(&elsewhere.real_path)
        .unwrap();

    for (workspace, folder) in [
        ("home", "outbox"),
        ("home", "state"),
        ("home", ""),
        ("business", "outbox"),
        ("business", "statements"),
        ("first", ""),
        ("first/2026", ""),
    ] {
        assert_eq!(
            processor.find_folder("home", &files.folder(workspace, folder)),
            Err(FolderProblem::InTheWay),
            "{workspace}/{folder}"
        );
    }
}

#[test]
fn the_configuration_counts_more_than_an_earlier_permission() {
    let (files, first, _) = with_two_folders();
    let processor = open(&without_statements(&files, "home"));
    permit(&processor, &first);
    drop(processor);

    let settings = without_statements(&files, "home");
    let outbox = files.folder("home", "outbox");
    let inside = files.folder("first/2026", "outbox");
    let processor = open(&settings.replace(&format!("{outbox:?}"), &format!("{inside:?}")));

    assert_eq!(
        statements_in(home(&processor), Some(&first)),
        Err(FolderProblem::NotPermitted)
    );
    assert_eq!(
        processor.find_folder("home", &first),
        Err(FolderProblem::InTheWay)
    );
}

#[test]
fn a_folder_that_cannot_be_used_is_told_apart() {
    let files = BankFiles::new(&["home"]);
    let processor = open(&files.settings("home", ""));

    for (folder, problem) in [
        (Path::new("statements"), UnusableFolder::NotAFullPath),
        (&files.folder("home", "missing"), UnusableFolder::NotFound),
    ] {
        let problem = FolderProblem::Unusable(problem);
        assert_eq!(processor.find_folder("home", folder), Err(problem));
        assert_eq!(statements_in(home(&processor), Some(folder)), Err(problem));
    }
}
