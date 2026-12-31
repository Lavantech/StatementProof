use std::fs;
use std::path::PathBuf;

use statementproof_local_workspace::{Configuration, LocalWorkspace, SetupProblem};
use statementproof_statement_files::WorkspaceProblem;
use statementproof_workspace_store::OpenProblem;

use crate::bank_files::BankFiles;
use crate::file_names::file_names;

fn open(text: &str) -> Result<LocalWorkspace, SetupProblem> {
    LocalWorkspace::open(Configuration::parse(text).unwrap())
}

#[test]
fn a_workspace_without_memory_leaves_no_database() {
    let files = BankFiles::new();

    drop(open(&files.settings("retention = \"stateless\"")).unwrap());
    assert_eq!(file_names(&files.folder("state")), [""; 0]);

    drop(open(&files.settings("")).unwrap());
    assert_eq!(file_names(&files.folder("state")).len(), 1);
}

#[test]
fn a_missing_folder_stops_the_start() {
    let files = BankFiles::new();
    let outbox = files.folder("outbox");
    fs::remove_dir(&outbox).unwrap();

    assert_eq!(
        open(&files.settings("")).unwrap_err(),
        SetupProblem::Folders(WorkspaceProblem::FolderUnavailable(outbox))
    );
}

#[test]
fn a_damaged_database_stops_the_start() {
    let files = BankFiles::new();
    drop(open(&files.settings("")).unwrap());
    let state = files.folder("state");
    let database = state.join(&file_names(&state)[0]);
    fs::write(database, "not a database").unwrap();

    assert_eq!(
        open(&files.settings("")).unwrap_err(),
        SetupProblem::State(OpenProblem::Damaged)
    );
}

#[test]
fn each_problem_says_what_is_wrong() {
    let folder = PathBuf::from;
    let problems = [
        (
            SetupProblem::Folders(WorkspaceProblem::FolderUnavailable(folder("/in"))),
            "cannot open the folder /in",
        ),
        (
            SetupProblem::Folders(WorkspaceProblem::FoldersOverlap(
                folder("/in"),
                folder("/in/out"),
            )),
            "the folders /in and /in/out overlap",
        ),
        (
            SetupProblem::State(OpenProblem::Unavailable),
            "the database cannot be opened",
        ),
        (
            SetupProblem::State(OpenProblem::FromANewerVersion),
            "the database comes from a newer version of StatementProof",
        ),
        (
            SetupProblem::State(OpenProblem::Damaged),
            "the database is damaged",
        ),
    ];
    for (problem, expected) in problems {
        assert_eq!(problem.to_string(), expected);
    }
}
