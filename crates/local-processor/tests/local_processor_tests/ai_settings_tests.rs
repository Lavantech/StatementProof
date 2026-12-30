use std::path::PathBuf;

use statementproof_ai_reading::Disclosure;
use statementproof_local_processor::{
    AiChoice, CloudProvider, Configuration, ConfigurationProblem, ModelSettings,
};

const FOLDERS: &str = "statements = [\"/in\"]\noutbox = \"/out\"\nstate = \"/state\"\n";
const LOCAL: &str = "[ai.local]\nmodel = \"synthetic\"\n";
const CLOUD: &str =
    "[ai.cloud]\nprovider = \"openai\"\nmodel = \"large\"\nkey_file = \"/keys/ai\"\n";

fn parse(choice: &str, tables: &str) -> Result<Option<ModelSettings>, ConfigurationProblem> {
    let text = format!("[workspaces.home]\n{FOLDERS}{choice}\n{tables}");
    let mut configuration = Configuration::parse(&text)?;
    Ok(configuration.workspaces.remove("home").unwrap().ai)
}

fn on_this_network(address: &str) -> ModelSettings {
    ModelSettings::Local {
        address: address.to_owned(),
        name: "synthetic".to_owned(),
    }
}

fn in_the_cloud() -> ModelSettings {
    ModelSettings::Cloud {
        provider: CloudProvider::OpenAi,
        name: "large".to_owned(),
        key_file: PathBuf::from("/keys/ai"),
    }
}

#[test]
fn ai_is_off_until_a_workspace_chooses_it() {
    assert_eq!(parse("", ""), Ok(None));
    assert_eq!(parse("", &format!("{LOCAL}{CLOUD}")), Ok(None));
}

#[test]
fn a_local_model_runs_on_this_computer_by_default() {
    assert_eq!(
        parse("ai = \"local\"", LOCAL),
        Ok(Some(on_this_network("http://127.0.0.1:11434")))
    );
    assert_eq!(
        parse(
            "ai = \"local\"",
            &format!("{LOCAL}address = \"http://nas.lan:11434\"")
        ),
        Ok(Some(on_this_network("http://nas.lan:11434")))
    );
}

#[test]
fn only_a_model_on_your_own_network_gets_the_full_text() {
    let local = on_this_network("http://nas.lan:11434");

    assert_eq!(parse("ai = \"cloud\"", CLOUD), Ok(Some(in_the_cloud())));
    assert_eq!(in_the_cloud().disclosure(), Disclosure::HiddenWords);
    assert_eq!(local.disclosure(), Disclosure::FullText);
}

#[test]
fn a_choice_needs_the_settings_of_its_model() {
    for (choice, tables, table) in [
        ("local", CLOUD, "[ai.local]"),
        ("cloud", LOCAL, "[ai.cloud]"),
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
        ("ai = \"cloud_with_full_text\"", CLOUD.to_owned()),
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
    assert_eq!(models.chosen(AiChoice::Cloud), Some(in_the_cloud()));
}
