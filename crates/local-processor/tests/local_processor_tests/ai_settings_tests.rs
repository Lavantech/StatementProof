use std::path::PathBuf;

use statementproof_local_processor::{
    AiChoice, AiSettings, CloudProvider, Configuration, ConfigurationProblem, ModelSettings,
};

const FOLDERS: &str = "statements = [\"/in\"]\noutbox = \"/out\"\nstate = \"/state\"\n";
const LOCAL: &str = "[ai.local]\nmodel = \"synthetic\"\n";
const CLOUD: &str =
    "[ai.cloud]\nprovider = \"openai\"\nmodel = \"large\"\nkey_file = \"/keys/ai\"\n";

fn parse(choice: &str, tables: &str) -> Result<Option<AiSettings>, ConfigurationProblem> {
    let text = format!("[workspaces.home]\n{FOLDERS}{choice}\n{tables}");
    let mut configuration = Configuration::parse(&text)?;
    Ok(configuration.workspaces.remove("home").unwrap().ai)
}

fn in_the_cloud(may_send_full_text: bool) -> AiSettings {
    AiSettings {
        model: ModelSettings::Cloud {
            provider: CloudProvider::OpenAi,
            name: "large".to_owned(),
            key_file: PathBuf::from("/keys/ai"),
        },
        may_send_full_text,
    }
}

#[test]
fn ai_is_off_until_a_workspace_chooses_it() {
    assert_eq!(parse("", ""), Ok(None));
    assert_eq!(parse("", &format!("{LOCAL}{CLOUD}")), Ok(None));
}

#[test]
fn a_local_model_reads_the_full_text_from_this_computer_by_default() {
    let local = |address: &str| {
        Ok(Some(AiSettings {
            model: ModelSettings::Local {
                address: address.to_owned(),
                name: "synthetic".to_owned(),
            },
            may_send_full_text: true,
        }))
    };

    assert_eq!(
        parse("ai = \"local\"", LOCAL),
        local("http://127.0.0.1:11434")
    );
    assert_eq!(
        parse(
            "ai = \"local\"",
            &format!("{LOCAL}address = \"http://nas.lan:11434\"")
        ),
        local("http://nas.lan:11434")
    );
}

#[test]
fn a_cloud_model_gets_the_full_text_only_after_a_separate_choice() {
    assert_eq!(
        parse("ai = \"cloud\"", CLOUD),
        Ok(Some(in_the_cloud(false)))
    );
    assert_eq!(
        parse("ai = \"cloud_with_full_text\"", CLOUD),
        Ok(Some(in_the_cloud(true)))
    );
}

#[test]
fn a_choice_needs_the_settings_of_its_model() {
    for (choice, tables, table) in [
        ("local", CLOUD, "[ai.local]"),
        ("cloud", LOCAL, "[ai.cloud]"),
        ("cloud_with_full_text", "", "[ai.cloud]"),
    ] {
        assert_eq!(
            parse(&format!("ai = \"{choice}\""), tables),
            Err(ConfigurationProblem::AiNotSet {
                workspace: "home".to_owned(),
                table,
            })
        );
    }
}

#[test]
fn anything_unknown_about_ai_is_refused() {
    let relative = CLOUD.replace("/keys/ai", "keys/ai");
    assert_eq!(
        parse("", &relative),
        Err(ConfigurationProblem::RelativePath(PathBuf::from("keys/ai")))
    );
    for (choice, tables) in [
        ("ai = true", String::new()),
        ("ai = \"always\"", String::new()),
        ("", "[ai.local]".to_owned()),
        ("", format!("{LOCAL}key = \"text\"")),
        ("", format!("{CLOUD}address = \"https://example.com\"")),
        ("", CLOUD.replace("openai", "other")),
        ("", "[ai.other]".to_owned()),
    ] {
        assert!(
            matches!(
                parse(choice, &tables),
                Err(ConfigurationProblem::Invalid(_))
            ),
            "{choice} {tables}"
        );
    }
}

#[test]
fn a_model_can_be_chosen_although_no_workspace_uses_it() {
    let text = format!("[workspaces.home]\n{FOLDERS}{CLOUD}");
    let models = Configuration::parse(&text).unwrap().models;

    assert_eq!(models.chosen(AiChoice::Local), None);
    assert_eq!(models.chosen(AiChoice::Cloud), Some(in_the_cloud(false)));
    assert_eq!(
        models.chosen(AiChoice::CloudWithFullText),
        Some(in_the_cloud(true))
    );
}
