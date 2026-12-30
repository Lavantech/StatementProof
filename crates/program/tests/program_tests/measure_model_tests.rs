use std::fs;
use std::process::Output;

use tempfile::tempdir;

use crate::fake_ollama::{FakeOllama, Mood};
use crate::perfect_ollama::perfect_ollama;
use crate::program::run;

const NO_SUCH_FOLDERS: &str = "\
[workspaces.home]
statements = [\"/missing/statements\"]
outbox = \"/missing/outbox\"
state = \"/missing/state\"
";

fn measure(settings: &str, arguments: &[&str]) -> Output {
    let folder = tempdir().unwrap();
    let config = folder.path().join("statementproof.toml");
    fs::write(&config, format!("{NO_SUCH_FOLDERS}{settings}")).unwrap();
    let command = ["measure-model", "--config", config.to_str().unwrap()];
    run(&[&command, arguments].concat())
}

fn local_model(address: &str) -> String {
    format!("[ai.local]\naddress = {address:?}\nmodel = \"synthetic\"\n")
}

fn problem(output: Output) -> String {
    assert_eq!(output.status.code(), Some(1));
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn a_model_that_reads_everything_right_is_good_enough_without_any_workspace() {
    let ollama = perfect_ollama();

    let output = measure(&local_model(&ollama.address()), &["--ai", "local"]);

    assert!(output.status.success());
    let report = String::from_utf8(output.stdout).unwrap();
    for title in ["Reading 1 of 3", "Reading 2 of 3", "Reading 3 of 3"] {
        assert!(report.contains(title), "{report}");
    }
    let rows = report.lines().filter(|line| line.ends_with("  right"));
    assert_eq!(rows.count(), 21);
    assert!(report.ends_with("Good enough: the model read every statement right each time.\n"));
}

#[test]
fn the_report_shows_what_a_weak_model_did_with_each_statement() {
    let ollama = FakeOllama::start(Mood::Right);

    let output = measure(&ollama.settings(), &["--ai", "local", "--times", "1"]);

    assert!(output.status.success());
    let report = String::from_utf8(output.stdout).unwrap();
    let row = |name: &str| {
        let row = report.lines().find(|line| line.starts_with(name)).unwrap();
        let columns = row.strip_prefix(name).unwrap().split_whitespace();
        columns.collect::<Vec<_>>()
    };
    let two_dates = row("Two printed dates");
    assert_eq!(two_dates[..7], ["6", "0", "0", "0", "0", "0", "0"]);
    assert!(two_dates[7].parse::<f32>().is_ok());
    assert_eq!(two_dates[8..], ["right"]);
    let without_a_sign = row("Payments without a sign");
    assert_eq!(without_a_sign[..7], ["5", "0", "0", "0", "0", "2", "0"]);
    assert_eq!(without_a_sign[8..], ["waits:", "balance_change_differs"]);
    let with_a_sign = row("Payments with a sign");
    assert_eq!(with_a_sign[..7], ["4", "2", "0", "0", "0", "1", "0"]);
    let conclusion = report.lines().last();
    let expected = "Not good enough: the model read 4 of 7 statements right.";
    assert_eq!(conclusion, Some(expected), "{report}");
}

#[test]
fn a_model_that_cannot_be_asked_is_named() {
    assert_eq!(
        problem(measure("", &["--ai", "cloud"])),
        "statementproof: the configuration has no [ai.cloud] table\n"
    );
    let nobody = local_model("http://127.0.0.1:1");
    assert_eq!(
        problem(measure(&nobody, &["--ai", "local"])),
        "statementproof: the model could not be reached or was too busy. Start it and try again\n"
    );
}

#[test]
fn a_model_has_to_be_chosen_and_asked_at_least_once() {
    let settings = local_model("http://127.0.0.1:1");
    for arguments in [
        &[][..],
        &["--ai", "nearby"],
        &["--ai", "local", "--times", "0"],
    ] {
        assert_eq!(measure(&settings, arguments).status.code(), Some(2));
    }
}
