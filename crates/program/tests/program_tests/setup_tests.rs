use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use serde_json::{Deserializer, Value, json};

use crate::assistant::start;
use crate::home::{CONFIG, Home};
use crate::program::PROGRAM;
use crate::reading_assistant::{agree, export};

const DATABASE: &str = ".local/share/statementproof/statementproof.sqlite";
const KEEPS_ITS_ARGUMENTS: &str = "echo \"$@\" >\"$HOME/arguments\"";
const REFUSES: &str = "echo 'statementproof already exists' >&2\nexit 1";

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn server(output: &str) -> Value {
    let settings = Deserializer::from_str(&output[output.find('{').unwrap()..]);
    let settings: Value = settings.into_iter().next().unwrap().unwrap();
    settings["mcpServers"]["statementproof"].clone()
}

#[tokio::test]
async fn the_first_use_needs_no_configuration_and_a_restart_remembers_the_folders() {
    let home = Home::new();
    home.output("setup", &[]);
    home.add_statement();

    let first = start(home.assistant()).await;
    agree(&first, "ask_for_folder", Some("~/Downloads/statements")).await;
    agree(&first, "ask_where_to_save", None).await;
    first.cancel().await.unwrap();
    let second = start(home.assistant()).await;
    let exported = export(&second).await;

    assert_eq!(exported["exports"].as_array().unwrap().len(), 1);
    let exports = home.path("StatementProof/exports");
    assert_eq!(mode(&exports), 0o700);
    assert_eq!(fs::read_dir(exports).unwrap().count(), 1);
    assert!(!home.path(CONFIG).exists());
}

#[test]
fn only_the_owner_can_read_what_the_first_use_creates() {
    let home = Home::new();

    let output = home.output("setup", &[]);

    assert!(output.contains("The first export asks you where to save the files.\n"));
    assert_eq!(mode(&home.path(DATABASE)), 0o600);
    assert_eq!(mode(&home.path(".local/share/statementproof")), 0o700);
    assert!(!home.path("StatementProof").exists());
}

#[test]
fn a_folder_that_others_can_read_is_named_by_every_setup_and_not_changed() {
    let home = Home::new();
    home.output("setup", &[]);
    let exports = home.path("it's $(touch pwned)");
    fs::create_dir(&exports).unwrap();
    fs::set_permissions(&exports, Permissions::from_mode(0o750)).unwrap();
    home.configure(&exports);

    for _ in 0..2 {
        let output = home.output("setup", &[]);

        assert_eq!(output.matches("may be able to read").count(), 1, "{output}");
        assert_eq!(mode(&exports), 0o750);
        let advice = output.lines().find(|line| line.starts_with("chmod "));
        let mut shell = std::process::Command::new("/bin/sh");
        shell.args(["-c", advice.unwrap()]);
        assert!(shell.current_dir(home.folder()).status().unwrap().success());
        assert_eq!(mode(&exports), 0o700);
        assert!(!home.path("pwned").exists());
        fs::set_permissions(&exports, Permissions::from_mode(0o750)).unwrap();
    }
}

#[test]
fn claude_code_is_connected_for_every_project() {
    let home = Home::with_claude_code(KEEPS_ITS_ARGUMENTS);

    let output = home.output("setup", &[]);

    assert!(output.contains("Connected Claude Code."));
    assert_eq!(
        fs::read_to_string(home.path("arguments")).unwrap(),
        format!("mcp add --scope user statementproof -- {PROGRAM} mcp\n")
    );
}

#[test]
fn claude_code_can_refuse_or_be_left_alone() {
    let refusing = Home::with_claude_code(REFUSES);
    let output = refusing.output("setup", &[]);
    assert!(output.contains("Did not change Claude Code: statementproof already exists\n"));

    let left_alone = Home::with_claude_code(KEEPS_ITS_ARGUMENTS);
    let output = left_alone.output("setup", &["--skip", "claude-code"]);
    assert!(!output.contains("Claude Code"));
    assert!(!left_alone.path("arguments").exists());

    assert!(
        Home::new()
            .output("setup", &[])
            .contains("Did not find Claude Code.\n")
    );
}

#[test]
fn another_assistant_gets_the_settings_to_copy() {
    let home = Home::new();
    let link = home.path("bin/statementproof");
    symlink(PROGRAM, &link).unwrap();

    let output = home.output("setup", &[]);

    assert_eq!(server(&output), json!({ "command": link, "args": ["mcp"] }));
}

#[test]
fn a_configuration_at_another_place_is_used_and_passed_on() {
    let home = Home::new();
    let exports = home.path("out");
    fs::create_dir(&exports).unwrap();
    home.configure(&exports);
    let config = home.text("settings.toml");
    fs::rename(home.path(CONFIG), &config).unwrap();

    let output = home.output("setup", &["--config", &config]);

    assert_eq!(server(&output)["args"], json!(["mcp", "--config", config]));
    let shown = format!("Exported files appear in {}\n", exports.display());
    assert!(output.contains(&shown), "{output}");
    assert!(!home.path("StatementProof").exists());
}

#[test]
fn a_setup_that_cannot_work_connects_nothing() {
    let home = Home::with_claude_code(KEEPS_ITS_ARGUMENTS);
    home.configure(&home.path("missing"));

    let problem = home.problem("setup", &[]);

    assert!(problem.contains("cannot open the folder"), "{problem}");
    assert!(!home.path("arguments").exists());
}
