use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use statementproof_local_processor::{
    AiSettings, CloudProvider, Configuration, ConfigurationProblem, FirstWorkspace, ModelSettings,
    first_configuration,
};

fn workspace(statements: &Path) -> FirstWorkspace<'_> {
    FirstWorkspace {
        name: "personal",
        statements,
        outbox: Path::new("/home/Zoë/\"exports\""),
        state: Path::new("/home/Zoë/back\\slash"),
        model: None,
    }
}

#[test]
fn a_first_configuration_is_read_back_with_the_same_folders() {
    let text = first_configuration(workspace(Path::new("/home/Zoë/statements"))).unwrap();

    let mut configuration = Configuration::parse(&text).unwrap();

    assert_eq!(configuration.workspaces.len(), 1);
    let workspace = configuration.workspaces.remove("personal").unwrap();
    assert_eq!(workspace.ai, None);
    let folders = workspace.folders;
    assert_eq!(folders.statements, [PathBuf::from("/home/Zoë/statements")]);
    assert_eq!(folders.outbox, Path::new("/home/Zoë/\"exports\""));
    assert_eq!(folders.state, Path::new("/home/Zoë/back\\slash"));
}

#[test]
fn a_model_chosen_at_the_start_is_used_and_a_cloud_model_sees_no_full_text() {
    for model in [
        ModelSettings::on_this_computer("synthetic"),
        ModelSettings::Cloud {
            provider: CloudProvider::OpenAi,
            name: "synthetic".to_owned(),
            key_file: PathBuf::from("/home/Zoë/ai-key"),
        },
    ] {
        let text = first_configuration(FirstWorkspace {
            model: Some(&model),
            ..workspace(Path::new("/home/Zoë/statements"))
        });

        let configuration = Configuration::parse(&text.unwrap()).unwrap();

        let expected = AiSettings {
            may_send_full_text: matches!(model, ModelSettings::Local { .. }),
            model,
        };
        assert_eq!(configuration.workspaces["personal"].ai, Some(expected));
    }
}

#[test]
fn a_folder_whose_name_is_not_text_is_refused() {
    let folder = Path::new(OsStr::from_bytes(b"/home/\xff"));

    let problem = first_configuration(workspace(folder)).unwrap_err();

    assert!(matches!(problem, ConfigurationProblem::Invalid(_)));
}
