use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use statementproof_application::{ExportFormat, MissingPostingDates};
use statementproof_local_processor::{Configuration, ConfigurationProblem, WorkspaceSettings};
use statementproof_workspace_store::Retention;

const FOLDERS: &str = "statements = [\"/in\", \"/more\"]\noutbox = \"/out\"\nstate = \"/state\"\n";

fn parse(name: &str, more: &str) -> Result<Configuration, ConfigurationProblem> {
    Configuration::parse(&format!("[workspaces.{name}]\n{FOLDERS}{more}"))
}

fn settings(more: &str) -> WorkspaceSettings {
    parse("home", more)
        .unwrap()
        .workspaces
        .remove("home")
        .unwrap()
}

#[test]
fn a_workspace_needs_only_its_folders() {
    let settings = settings("");

    assert_eq!(
        settings.folders.statements,
        [Path::new("/in"), Path::new("/more")]
    );
    assert_eq!(settings.folders.outbox, Path::new("/out"));
    assert_eq!(settings.folders.state, Path::new("/state"));
    assert_eq!(settings.retention, Retention::Persistent);
    assert_eq!(
        settings.policy.missing_posting_dates,
        MissingPostingDates::BlockExport
    );
    assert_eq!(
        settings.policy.export_formats,
        BTreeSet::from([ExportFormat::Ofx])
    );
}

#[test]
fn any_of_the_export_formats_can_be_chosen() {
    let formats = |written: &str| {
        settings(&format!("export_formats = {written}"))
            .policy
            .export_formats
    };

    assert_eq!(formats("[\"csv\"]"), BTreeSet::from([ExportFormat::Csv]));
    assert_eq!(
        formats("[\"xlsx\", \"ofx\", \"xlsx\"]"),
        BTreeSet::from([ExportFormat::Ofx, ExportFormat::Xlsx])
    );
    assert_eq!(
        parse("home", "export_formats = []").unwrap_err(),
        ConfigurationProblem::NoExportFormat("home".to_owned())
    );
}

#[test]
fn each_retention_mode_can_be_chosen() {
    let modes = [
        ("\"persistent\"", Retention::Persistent),
        ("\"stateless\"", Retention::Stateless),
        (
            "{ hybrid = { days_after_export = 30 } }",
            Retention::Hybrid {
                days_after_export: 30,
            },
        ),
    ];
    for (written, expected) in modes {
        assert_eq!(
            settings(&format!("retention = {written}")).retention,
            expected
        );
    }
}

#[test]
fn missing_posting_dates_can_be_replaced_only_by_the_owner() {
    let policy = |written: &str| {
        settings(&format!("missing_posting_dates = \"{written}\""))
            .policy
            .missing_posting_dates
    };

    assert_eq!(policy("block_export"), MissingPostingDates::BlockExport);
    assert_eq!(
        policy("use_transaction_dates"),
        MissingPostingDates::UseTransactionDates
    );
}

#[test]
fn anything_unknown_or_missing_is_refused() {
    let unclear = [
        "[workspaces.home]\noutbox = \"/out\"\nstate = \"/state\"".to_owned(),
        format!("[workspaces.home]\n{FOLDERS}approve = true"),
        format!("[workspaces.home]\n{FOLDERS}retention = \"forever\""),
        format!("[workspaces.home]\n{FOLDERS}export_formats = [\"pdf\"]"),
        format!("[workspaces.home]\n{FOLDERS}retention = {{ hybrid = {{ days = 3 }} }}"),
        format!("[workspaces.home]\n{FOLDERS}missing_posting_dates = \"guess\""),
        format!("cloud = true\n[workspaces.home]\n{FOLDERS}"),
        format!("[workspaces.home]\n{FOLDERS}[review]\npassword_file = \"/password\""),
        "not toml".to_owned(),
    ];
    for text in unclear {
        let problem = Configuration::parse(&text).unwrap_err();
        assert!(
            matches!(problem, ConfigurationProblem::Invalid(_)),
            "{text}"
        );
    }
}

#[test]
fn a_configuration_without_a_workspace_is_refused() {
    assert_eq!(
        Configuration::parse("[workspaces]").unwrap_err(),
        ConfigurationProblem::NoWorkspace
    );
}

#[test]
fn workspace_names_are_short_and_plain() {
    let longest = "a".repeat(64);
    for accepted in ["home", "joint-2", "side_business", &longest] {
        assert!(parse(accepted, "").is_ok(), "{accepted}");
    }
    for refused in ["Home", "a b", "../up", "é", "", &"a".repeat(65)] {
        assert_eq!(
            parse(&format!("{refused:?}"), "").unwrap_err(),
            ConfigurationProblem::WorkspaceName(refused.to_owned())
        );
    }
}

#[test]
fn every_folder_needs_its_full_path() {
    for folder in ["/in", "/more", "/out", "/state"] {
        let relative = &folder[1..];
        let text = format!("[workspaces.home]\n{FOLDERS}").replace(folder, relative);
        assert_eq!(
            Configuration::parse(&text).unwrap_err(),
            ConfigurationProblem::RelativePath(PathBuf::from(relative))
        );
    }
}

#[test]
fn an_assistant_passes_answers_only_when_the_owner_allows_it() {
    let assistant = |written: &str| {
        let text = format!("[workspaces.home]\n{FOLDERS}\n{written}");
        Configuration::parse(&text).map(|configuration| configuration.assistant)
    };

    for off in ["", "[assistant]\nmay_pass_answers = false"] {
        assert!(!assistant(off).unwrap().may_pass_answers, "{off}");
    }
    let on = assistant("[assistant]\nmay_pass_answers = true").unwrap();
    assert!(on.may_pass_answers);
    for unclear in [
        "[assistant]",
        "[assistant]\nmay_pass_answers = \"yes\"",
        "[assistant]\nmay_pass_answers = true\nmay_approve = true",
    ] {
        assert!(matches!(
            assistant(unclear).unwrap_err(),
            ConfigurationProblem::Invalid(_)
        ));
    }
}

#[test]
fn a_configuration_is_read_from_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("statementproof.toml");
    assert_eq!(
        Configuration::read(&path).unwrap_err(),
        ConfigurationProblem::Unreadable
    );

    fs::write(&path, format!("[workspaces.home]\n{FOLDERS}")).unwrap();

    assert_eq!(Configuration::read(&path).unwrap().workspaces.len(), 1);
}

#[test]
fn each_problem_says_what_to_change() {
    let problems = [
        (
            ConfigurationProblem::Unreadable,
            "the configuration file cannot be read",
        ),
        (
            ConfigurationProblem::Invalid("line 3".to_owned()),
            "the configuration is not valid: line 3",
        ),
        (
            ConfigurationProblem::NoWorkspace,
            "the configuration names no workspace",
        ),
        (
            ConfigurationProblem::NoExportFormat("home".to_owned()),
            "the workspace home needs at least one of ofx, csv and xlsx in export_formats",
        ),
        (
            ConfigurationProblem::WorkspaceName("A".to_owned()),
            "the workspace name \"A\" may only use a to z, 0 to 9, - and _, and at most 64 characters",
        ),
        (
            ConfigurationProblem::RelativePath(PathBuf::from("in")),
            "write the full path of in",
        ),
        (
            ConfigurationProblem::AiNotSet {
                workspace: "home".to_owned(),
                table: "[ai.local]",
            },
            "the workspace home uses AI, but the configuration has no [ai.local] table",
        ),
    ];
    for (problem, expected) in problems {
        assert_eq!(problem.to_string(), expected);
    }
}
