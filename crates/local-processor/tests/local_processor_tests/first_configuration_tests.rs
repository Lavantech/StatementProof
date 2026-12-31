use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use statementproof_local_processor::{
    Configuration, ConfigurationProblem, FirstWorkspace, first_configuration,
};

fn workspace(statements: &Path) -> FirstWorkspace<'_> {
    FirstWorkspace {
        name: "personal",
        statements,
        outbox: Path::new("/home/Zoë/\"exports\""),
        state: Path::new("/home/Zoë/back\\slash"),
    }
}

#[test]
fn a_first_configuration_is_read_back_with_the_same_folders() {
    let text = first_configuration(workspace(Path::new("/home/Zoë/statements"))).unwrap();

    let mut configuration = Configuration::parse(&text).unwrap();

    assert_eq!(configuration.workspaces.len(), 1);
    let workspace = configuration.workspaces.remove("personal").unwrap();
    let folders = workspace.folders;
    assert_eq!(folders.statements, [PathBuf::from("/home/Zoë/statements")]);
    assert_eq!(folders.outbox, Path::new("/home/Zoë/\"exports\""));
    assert_eq!(folders.state, Path::new("/home/Zoë/back\\slash"));
}

#[test]
fn a_folder_whose_name_is_not_text_is_refused() {
    let folder = Path::new(OsStr::from_bytes(b"/home/\xff"));

    let problem = first_configuration(workspace(folder)).unwrap_err();

    assert!(matches!(problem, ConfigurationProblem::Invalid(_)));
}
