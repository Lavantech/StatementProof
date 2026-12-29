#[path = "support/bank_files.rs"]
mod bank_files;
#[path = "support/file_names.rs"]
mod file_names;
#[path = "../../pdf-statements/tests/support/mod.rs"]
mod pdf;

use std::fs;
use std::path::PathBuf;

use bank_files::BankFiles;
use file_names::file_names;
use syncengine_local_processor::{Configuration, LocalProcessor, SetupProblem};
use syncengine_statement_files::WorkspaceProblem;
use syncengine_workspace_store::OpenProblem;

fn open(text: &str) -> Result<LocalProcessor, SetupProblem> {
    LocalProcessor::open(&Configuration::parse(text).unwrap())
}

#[test]
fn each_workspace_keeps_its_own_folders_and_retention() {
    let files = BankFiles::new(&["first", "second"]);
    files.add_month("second", 0);

    let processor = open(&format!(
        "{}{}",
        files.settings("first", "retention = \"stateless\""),
        files.settings("second", ""),
    ))
    .unwrap();

    let groups: Vec<(&str, usize)> = processor
        .workspaces()
        .iter()
        .map(|(name, workspace)| (name.as_str(), workspace.take_in().unwrap().groups.len()))
        .collect();
    assert_eq!(groups, [("first", 0), ("second", 1)]);
    assert_eq!(file_names(&files.folder("first", "state")), [""; 0]);
    assert_eq!(file_names(&files.folder("second", "state")).len(), 1);
    assert_eq!(file_names(&files.folder("second", "outbox")), [""; 0]);
}

#[test]
fn a_missing_folder_stops_the_start() {
    let files = BankFiles::new(&["home"]);
    let outbox = files.folder("home", "outbox");
    fs::remove_dir(&outbox).unwrap();

    assert_eq!(
        open(&files.settings("home", "")).unwrap_err(),
        SetupProblem::Folders(WorkspaceProblem::FolderUnavailable(outbox))
    );
}

#[test]
fn a_damaged_database_stops_the_start() {
    let files = BankFiles::new(&["home"]);
    drop(open(&files.settings("home", "")).unwrap());
    let state = files.folder("home", "state");
    let database = state.join(&file_names(&state)[0]);
    fs::write(database, "not a database").unwrap();

    assert_eq!(
        open(&files.settings("home", "")).unwrap_err(),
        SetupProblem::State {
            workspace: "home".to_owned(),
            problem: OpenProblem::Damaged
        }
    );
}

#[test]
fn each_problem_names_the_folder_or_the_workspace() {
    let state = |problem| SetupProblem::State {
        workspace: "home".to_owned(),
        problem,
    };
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
            state(OpenProblem::Unavailable),
            "the database of the workspace home cannot be opened",
        ),
        (
            state(OpenProblem::FromANewerVersion),
            "the database of the workspace home comes from a newer version of SyncEngine",
        ),
        (
            state(OpenProblem::Damaged),
            "the database of the workspace home is damaged",
        ),
    ];
    for (problem, expected) in problems {
        assert_eq!(problem.to_string(), expected);
    }
}
