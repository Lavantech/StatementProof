use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use statementproof_application::ExportFormat::{Csv, Ofx};
use statementproof_application::ExportScope::NewAndCorrected;
use statementproof_local_workspace::{
    Configuration, FolderProblem, LocalWorkspace, PlannedFolder, UnusableFolder,
};

use crate::bank_files::BankFiles;
use crate::file_names::file_names;
use crate::made_up_assistant::read_everything;
use crate::mood::Mood;

fn open(files: &BankFiles) -> LocalWorkspace {
    let outbox = format!("outbox = {:?}\n", files.folder("outbox"));
    let settings = files.settings("").replace(&outbox, "");
    LocalWorkspace::open(Configuration::parse(&settings).unwrap()).unwrap()
}

fn plan(workspace: &LocalWorkspace, folder: &Path) -> PlannedFolder {
    workspace.plan_export_folder(folder).unwrap()
}

fn real_path(files: &BankFiles, folder: &str) -> PathBuf {
    fs::canonicalize(files.folder("")).unwrap().join(folder)
}

#[test]
fn the_chosen_folder_is_created_and_remembered() {
    let files = BankFiles::new();
    let workspace = open(&files);
    let usual = Path::new("~/StatementProof/exports");
    assert_eq!(workspace.export_folder(), Ok(None));
    assert_eq!(workspace.suggested_export_folder().unwrap(), usual);
    assert_eq!(workspace.has_outbox(), Ok(false));
    let [first, second] = ["first", "second"].map(|name| plan(&workspace, &files.folder(name)));

    workspace.save_exports_in(&first).unwrap();

    assert!(files.folder("first").is_dir() && !files.folder("second").exists());
    let chosen = real_path(&files, "first");
    for workspace in [workspace, open(&files)] {
        assert_eq!(workspace.export_folder(), Ok(Some(chosen.clone())));
        assert_eq!(workspace.suggested_export_folder(), Ok(chosen.clone()));
        assert_eq!(workspace.has_outbox(), Ok(true));
        assert_eq!(workspace.saves_exports_in(&first), Ok(true));
        assert_eq!(workspace.saves_exports_in(&second), Ok(false));
    }
    assert!(!files.folder("second").exists());
}

#[test]
fn a_chosen_folder_that_was_deleted_is_created_again() {
    let files = BankFiles::new();
    let workspace = open(&files);
    let folder = files.folder("budget/2026");
    let planned = plan(&workspace, &folder);
    workspace.save_exports_in(&planned).unwrap();

    fs::remove_dir_all(files.folder("budget")).unwrap();
    assert_eq!(workspace.has_outbox(), Ok(true));
    assert!(folder.is_dir());

    fs::remove_dir_all(files.folder("budget")).unwrap();
    assert_eq!(workspace.saves_exports_in(&planned), Ok(true));
    assert!(folder.is_dir());
}

#[test]
fn a_link_or_a_file_in_place_of_the_chosen_folder_is_not_used() {
    let files = BankFiles::new();
    let workspace = open(&files);
    let folder = files.folder("budget/2026");
    let planned = plan(&workspace, &folder);
    workspace.save_exports_in(&planned).unwrap();
    let elsewhere = files.folder("elsewhere");
    fs::create_dir(&elsewhere).unwrap();

    fs::remove_dir(&folder).unwrap();
    symlink(&elsewhere, &folder).unwrap();
    assert_eq!(workspace.has_outbox(), Ok(false));

    fs::remove_dir_all(files.folder("budget")).unwrap();
    symlink(&elsewhere, files.folder("budget")).unwrap();
    assert_eq!(workspace.saves_exports_in(&planned), Ok(false));
    assert_eq!(file_names(&elsewhere), [""; 0]);

    fs::remove_file(files.folder("budget")).unwrap();
    fs::write(files.folder("budget"), "").unwrap();
    assert_eq!(workspace.has_outbox(), Ok(false));
}

#[test]
fn the_configured_outbox_counts_more_than_a_choice() {
    let files = BankFiles::new();
    let workspace = open(&files);
    let chosen = plan(&workspace, &files.folder("chosen"));
    workspace.save_exports_in(&chosen).unwrap();

    let configuration = Configuration::parse(&files.settings("")).unwrap();
    let workspace = LocalWorkspace::open(configuration).unwrap();

    assert_eq!(workspace.export_folder(), Ok(Some(files.folder("outbox"))));
    assert_eq!(workspace.has_outbox(), Ok(true));
}

#[test]
fn nothing_is_exported_before_a_folder_is_chosen() {
    let files = BankFiles::new();
    files.add_month(0);
    let workspace = open(&files);
    let export = |format| {
        let recorded = workspace.statements(&BTreeSet::new()).unwrap();
        workspace.export(NewAndCorrected, &recorded, &BTreeSet::from([format]))
    };
    assert_eq!(export(Ofx), Ok(Vec::new()));
    read_everything(Mood::Careful, &workspace);
    workspace.process().unwrap();
    assert_eq!(export(Ofx), Err(FolderProblem::NoneForExports));

    let folder = plan(&workspace, &files.folder("chosen"));
    workspace.save_exports_in(&folder).unwrap();

    assert_eq!(export(Ofx).unwrap().len(), 1);
    let recorded = workspace.statements(&BTreeSet::new()).unwrap();
    let is_left = |format| {
        workspace.has_something_to_export(NewAndCorrected, &recorded, &BTreeSet::from([format]))
    };
    assert_eq!([is_left(Ofx), is_left(Csv)], [false, true]);
    assert_eq!(file_names(&files.folder("chosen")).len(), 1);
}

#[test]
fn an_earlier_export_is_named_while_its_file_exists() {
    let files = BankFiles::new();
    files.add_month(0);
    let workspace = open(&files);
    let folder = plan(&workspace, &files.folder("budget"));
    workspace.save_exports_in(&folder).unwrap();
    read_everything(Mood::Careful, &workspace);
    let recorded = || {
        let review = workspace.process().unwrap();
        workspace.statements(&review.recorded()).unwrap()
    };
    let folders = || {
        let recorded = recorded();
        let earlier = workspace.earlier_exports(NewAndCorrected, &recorded, &BTreeSet::new());
        let folders = earlier.iter().filter_map(|earlier| earlier.folder);
        folders.map(Path::to_path_buf).collect::<Vec<_>>()
    };
    assert_eq!(folders(), [PathBuf::new(); 0]);

    let exports = workspace.export(NewAndCorrected, &recorded(), &BTreeSet::new());

    assert_eq!(exports.unwrap().len(), 1);
    assert_eq!(folders(), [folder.real_path.clone()]);
    fs::remove_dir_all(&folder.real_path).unwrap();
    assert_eq!(folders(), [PathBuf::new(); 0]);
}

#[test]
fn a_folder_that_cannot_hold_exports_is_refused() {
    let files = BankFiles::new();
    files.add_month(0);
    let workspace = open(&files);
    let file = files.folder("statements/synthetic-card-1234-0.pdf");

    for (folder, problem) in [
        (files.folder("state/new"), FolderProblem::InTheWay),
        (file, FolderProblem::Unusable(UnusableFolder::Unwritable)),
    ] {
        assert_eq!(workspace.plan_export_folder(&folder), Err(problem));
    }
    let planned = plan(&workspace, &files.folder("taken"));
    fs::write(files.folder("taken"), "").unwrap();
    assert_eq!(
        workspace.save_exports_in(&planned),
        Err(FolderProblem::Unusable(UnusableFolder::Unwritable))
    );
    assert_eq!(workspace.export_folder(), Ok(None));
}
