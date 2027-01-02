use std::fs;
use std::path::Path;

use crate::fake_assistants::{PERFECT, WEAK, home_with_claude_code, home_with_codex};
use crate::home::Home;
use crate::right_reading::MOST_STATEMENTS;

const COMMAND: &str = "measure-model";

#[test]
fn a_model_that_reads_everything_right_is_good_enough() {
    let home = home_with_claude_code();

    let report = home.output(COMMAND, &[PERFECT]);

    for title in ["Reading 1 of 3", "Reading 2 of 3", "Reading 3 of 3"] {
        assert!(report.contains(title), "{report}");
    }
    let rows = report.lines().filter(|line| line.ends_with("  right"));
    assert_eq!(rows.count(), 21, "{report}");
    assert!(report.ends_with("Good enough: the model read every statement right each time.\n"));
}

#[test]
fn the_report_shows_what_a_weak_model_did_with_each_statement() {
    let home = home_with_claude_code();

    let report = home.output(COMMAND, &[WEAK, "--times", "1"]);

    let row = |name: &str| {
        let row = report.lines().find(|line| line.starts_with(name)).unwrap();
        let columns = row.strip_prefix(name).unwrap().split_whitespace();
        columns.collect::<Vec<_>>()
    };
    let one_date = ["5", "0", "0", "0", "0", "0", "0", "0", "right"];
    assert_eq!(row("One printed date"), one_date);
    let fee_and_interest_as_purchases = ["6", "0", "0", "0", "0", "2", "0", "0", "WRONG,"];
    assert_eq!(row("Two printed dates")[..9], fee_and_interest_as_purchases);
    let without_a_sign = ["5", "0", "0", "0", "0", "2", "0", "0", "waits:"];
    assert_eq!(row("Payments without a sign")[..9], without_a_sign);
    let without_foreign_details = ["4", "1", "0", "0", "0", "0", "0", "3", "waits:"];
    assert_eq!(row("Foreign amounts")[..9], without_foreign_details);
    let conclusion = report.lines().last();
    let expected = "Not good enough: the model read 2 of 7 statements right.";
    assert_eq!(conclusion, Some(expected), "{report}");
}

#[test]
fn claude_code_gets_the_made_up_statements_and_nothing_else() {
    let home = home_with_claude_code();

    home.output(COMMAND, &[PERFECT, "--times", "1"]);

    let arguments = fs::read_to_string(home.path("arguments")).unwrap();
    for option in [
        "--strict-mcp-config\n",
        "--allowedTools\nmcp__statementproof\n",
        "--tools\n\n",
        "--restricted\n",
        "--no-session-persistence\n",
    ] {
        assert!(arguments.contains(option), "{arguments}");
    }
    let folder = fs::read_to_string(home.path("folder")).unwrap();
    assert!(!Path::new(folder.trim()).exists());
    assert!(!home.path(".local").exists() && !home.path("StatementProof").exists());
}

#[test]
fn codex_gets_the_made_up_statements_and_nothing_else() {
    let home = home_with_codex();

    let report = home.output(COMMAND, &[PERFECT, "--assistant", "codex", "--times", "1"]);

    assert!(report.contains("Good enough"), "{report}");
    let arguments = fs::read_to_string(home.path("arguments")).unwrap();
    for option in [
        "--ignore-user-config\n",
        "--ignore-rules\n",
        "--ephemeral\n",
        "--sandbox\nread-only\n",
        "--disable\nshell_tool\n",
        "--web-search\ndisabled\n",
    ] {
        assert!(arguments.contains(option), "{arguments}");
    }
    let folder = fs::read_to_string(home.path("folder")).unwrap();
    assert!(!Path::new(folder.trim()).exists());
}

#[test]
fn the_wanted_effort_reaches_the_assistant() {
    for (home, assistant) in [
        (home_with_claude_code(), "claude-code"),
        (home_with_codex(), "codex"),
    ] {
        let wanted = [PERFECT, "--assistant", assistant, "--times", "1"];

        home.output(COMMAND, &wanted);
        let usual = fs::read_to_string(home.path("arguments")).unwrap();
        home.output(COMMAND, &[&wanted[..], &["--effort", "high"]].concat());
        let more = fs::read_to_string(home.path("arguments")).unwrap();

        assert!(!usual.contains("--effort"), "{usual}");
        assert!(more.contains("--effort\nhigh\n"), "{more}");
    }
}

#[test]
fn many_varied_statements_share_one_row_of_the_report() {
    let count = MOST_STATEMENTS.to_string();
    let wanted = ["--statements", &count, "--times", "1"];
    let row = |report: &str| {
        let row = report.lines().find(|line| line.starts_with("33 varied"));
        row.unwrap().to_owned()
    };

    let right = home_with_claude_code().output(COMMAND, &[&[PERFECT], &wanted[..]].concat());
    let weak = home_with_claude_code().output(COMMAND, &[&[WEAK], &wanted[..]].concat());

    assert!(row(&right).ends_with("  33 right"), "{right}");
    assert!(right.ends_with("Good enough: the model read every statement right each time.\n"));
    assert!(row(&weak).contains(" waits: "), "{weak}");
}

#[test]
fn what_stops_an_assistant_is_shown() {
    for (assistant, problem) in [
        (
            "claude-code",
            "Claude Code is not installed. Install it first",
        ),
        ("codex", "Codex is not installed. Install it first"),
        (
            "claude-desktop",
            "Claude Desktop cannot read without a person",
        ),
    ] {
        let shown = Home::new().problem(COMMAND, &[PERFECT, "--assistant", assistant]);
        assert_eq!(shown, format!("statementproof: {problem}\n"));
    }

    for shown_on in ["1", "2"] {
        let script = format!("echo 'Please run /login' >&{shown_on}\nexit 1");
        let problem = Home::with_claude_code(&script).problem(COMMAND, &[PERFECT]);
        let expected = "statementproof: Claude Code stopped: Please run /login\n";
        assert_eq!(problem, expected);
    }
}

#[test]
fn a_model_that_reads_nothing_is_not_good_enough() {
    let home = Home::with_claude_code("exit 0");

    let report = home.output(COMMAND, &[PERFECT, "--times", "1"]);

    let waiting = report
        .lines()
        .filter(|line| line.ends_with("  waits: pages_not_read"));
    assert_eq!(waiting.count(), 7, "{report}");
}

#[test]
fn a_model_has_to_be_named_and_asked_at_least_once() {
    let home = Home::new();
    for arguments in [&[][..], &[PERFECT, "--times", "0"]] {
        assert_eq!(home.run(COMMAND, arguments).status.code(), Some(2));
    }
}
