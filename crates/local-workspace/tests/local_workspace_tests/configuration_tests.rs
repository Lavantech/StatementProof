use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use statementproof_application::{ExportFormat, MissingPostingDates};
use statementproof_local_workspace::{Configuration, ConfigurationProblem};
use statementproof_workspace_store::Retention;

const FOLDERS: &str = "statements = [\"/in\", \"/more\"]\noutbox = \"/out\"\nstate = \"/state\"\n";

fn parse(more: &str) -> Result<Configuration, ConfigurationProblem> {
    Configuration::parse(&format!("{FOLDERS}{more}"))
}

fn problem(text: &str) -> String {
    let problem = Configuration::parse(text).unwrap_err();
    assert!(
        matches!(problem, ConfigurationProblem::Invalid(_)),
        "{text}"
    );
    problem.to_string()
}

#[test]
fn a_configuration_needs_only_its_folders() {
    let written = parse("").unwrap();
    let default = Configuration::with_state("/state".into());

    assert_eq!(written.statements, [Path::new("/in"), Path::new("/more")]);
    assert_eq!(default.statements, [Path::new(""); 0]);
    assert_eq!(written.outbox.as_deref(), Some(Path::new("/out")));
    assert_eq!(default.outbox, None);
    for configuration in [written, default] {
        assert_eq!(configuration.state, Path::new("/state"));
        assert_eq!(configuration.retention, Retention::Persistent);
        assert_eq!(
            configuration.missing_posting_dates,
            MissingPostingDates::BlockExport
        );
        assert_eq!(
            configuration.export_formats,
            BTreeSet::from([ExportFormat::Ofx])
        );
        assert_eq!(configuration.server, None);
        assert!(!configuration.assistant.may_pass_answers);
    }
}

#[test]
fn any_of_the_export_formats_can_be_chosen() {
    let formats = |written: &str| {
        let configuration = parse(&format!("export_formats = {written}"));
        configuration.unwrap().export_formats
    };

    assert_eq!(formats("[\"csv\"]"), BTreeSet::from([ExportFormat::Csv]));
    assert_eq!(
        formats("[\"xlsx\", \"ofx\", \"xlsx\"]"),
        BTreeSet::from([ExportFormat::Ofx, ExportFormat::Xlsx])
    );
    let nothing = problem(&format!("{FOLDERS}export_formats = []"));
    assert!(nothing.contains("name at least one of ofx, csv and xlsx"));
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
        let configuration = parse(&format!("retention = {written}")).unwrap();
        assert_eq!(configuration.retention, expected);
    }
}

#[test]
fn missing_posting_dates_can_be_replaced_only_by_the_owner() {
    for (written, expected) in [
        ("block_export", MissingPostingDates::BlockExport),
        (
            "use_transaction_dates",
            MissingPostingDates::UseTransactionDates,
        ),
    ] {
        let configuration = parse(&format!("missing_posting_dates = \"{written}\"")).unwrap();
        assert_eq!(configuration.missing_posting_dates, expected);
    }
}

#[test]
fn anything_unknown_or_missing_is_refused() {
    problem("statements = [\"/in\"]\noutbox = \"/out\"");
    problem("not toml");
    for more in [
        "approve = true",
        "retention = \"forever\"",
        "export_formats = [\"pdf\"]",
        "retention = { hybrid = { days = 3 } }",
        "missing_posting_dates = \"guess\"",
        "[review]\npassword_file = \"/password\"",
    ] {
        problem(&format!("{FOLDERS}{more}"));
    }
}

#[test]
fn every_folder_needs_its_full_path() {
    for folder in ["/in", "/more", "/out", "/state"] {
        let relative = &folder[1..];
        let problem = problem(&FOLDERS.replace(&format!("{folder:?}"), &format!("{relative:?}")));
        let expected = format!("write the full path of {relative}");
        assert!(problem.contains(&expected), "{problem}");
    }
}

#[test]
fn tesseract_is_looked_for_unless_the_owner_names_it() {
    assert_eq!(parse("").unwrap().tesseract, None);

    let named = parse("tesseract = \"/programs/tesseract\"").unwrap();
    assert_eq!(
        named.tesseract.as_deref(),
        Some(Path::new("/programs/tesseract"))
    );

    let problem = problem(&format!("{FOLDERS}tesseract = \"tesseract\""));
    assert!(
        problem.contains("write the full path of tesseract"),
        "{problem}"
    );
}

#[test]
fn an_assistant_passes_answers_only_when_the_owner_allows_it() {
    for (written, expected) in [("false", false), ("true", true)] {
        let configuration = parse(&format!("[assistant]\nmay_pass_answers = {written}"));
        assert_eq!(configuration.unwrap().assistant.may_pass_answers, expected);
    }
    for unclear in [
        "[assistant]",
        "[assistant]\nmay_pass_answers = \"yes\"",
        "[assistant]\nmay_pass_answers = true\nmay_approve = true",
    ] {
        problem(&format!("{FOLDERS}{unclear}"));
    }
}

#[test]
fn a_configuration_is_read_from_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("statementproof.toml");
    let problem = Configuration::read(&path).unwrap_err();
    assert_eq!(problem, ConfigurationProblem::Unreadable);
    assert_eq!(problem.to_string(), "the configuration file cannot be read");

    fs::write(&path, FOLDERS).unwrap();

    let configuration = Configuration::read(&path).unwrap();
    assert_eq!(configuration.outbox.as_deref(), Some(Path::new("/out")));
}

#[test]
fn the_outbox_can_be_left_open() {
    let configuration = Configuration::parse("state = \"/state\"").unwrap();

    assert_eq!(configuration.outbox, None);
}
