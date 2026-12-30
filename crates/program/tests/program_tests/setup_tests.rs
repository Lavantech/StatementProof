use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use tokio::process::Command;

use crate::assistant::{ask, process, start};
use crate::program::{PROGRAM, run_at_home};
use crate::synthetic_statement::{csv_of, pdf_of};

const CONFIG: &str = ".config/statementproof/config.toml";
const DATABASE: &str = ".local/share/statementproof/personal/statementproof.sqlite";
const KEEPS_ITS_ARGUMENTS: &str = "#!/bin/sh\necho \"$@\" >\"$HOME/arguments\"\n";
const REFUSES: &str = "#!/bin/sh\necho 'statementproof already exists' >&2\nexit 1\n";

struct Home {
    folder: TempDir,
}

impl Home {
    fn new() -> Self {
        let folder = tempdir().unwrap();
        fs::create_dir(folder.path().join("bin")).unwrap();
        Self { folder }
    }

    fn with_claude_code(script: &str) -> Self {
        let home = Self::new();
        let claude = home.path("bin/claude");
        fs::write(&claude, script).unwrap();
        fs::set_permissions(claude, Permissions::from_mode(0o755)).unwrap();
        home
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn text(&self, name: &str) -> String {
        self.path(name).to_str().unwrap().to_owned()
    }

    fn set_up(&self, options: &[&str]) -> String {
        let output = run_at_home(self.folder.path(), &[&["setup"], options].concat());
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    }

    fn problem(&self, options: &[&str]) -> String {
        let output = run_at_home(self.folder.path(), &[&["setup"], options].concat());
        assert_eq!(output.status.code(), Some(1));
        String::from_utf8(output.stderr).unwrap()
    }

    fn assistant(&self) -> Command {
        let mut command = Command::new(PROGRAM);
        command
            .arg("mcp")
            .env_clear()
            .env("HOME", self.folder.path());
        command
    }
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn server(output: &str) -> Value {
    let settings: Value = serde_json::from_str(&output[output.find('{').unwrap()..]).unwrap();
    settings["mcpServers"]["statementproof"].clone()
}

#[tokio::test]
async fn after_the_setup_an_assistant_exports_and_a_second_setup_changes_nothing() {
    let home = Home::new();
    let output = home.set_up(&[]);
    assert!(output.starts_with(&format!("Created {}\n", home.text(CONFIG))));
    let statements = home.path("StatementProof/statements");
    fs::write(statements.join("one.csv"), csv_of(0)).unwrap();
    fs::write(statements.join("one.pdf"), pdf_of(0)).unwrap();

    let assistant = start(home.assistant()).await;
    assert_eq!(process(&assistant).await["recorded"], 1);
    let exported = ask(&assistant, "export_statements").await;
    assert_eq!(exported["exports"].as_array().unwrap().len(), 1);
    assistant.cancel().await.unwrap();
    let configuration = fs::read_to_string(home.path(CONFIG)).unwrap();

    let output = home.set_up(&[]);

    assert!(output.starts_with(&format!("Kept {}\n", home.text(CONFIG))));
    assert_eq!(
        fs::read_to_string(home.path(CONFIG)).unwrap(),
        configuration
    );
    assert_eq!(
        fs::read_to_string(statements.join("one.csv")).unwrap(),
        csv_of(0)
    );
    let exports = fs::read_dir(home.path("StatementProof/exports")).unwrap();
    assert_eq!(exports.count(), 1);
    let assistant = start(home.assistant()).await;
    let exported = ask(&assistant, "export_statements").await;
    assert_eq!(exported["exports"], json!([]));
}

#[test]
fn only_the_owner_can_read_what_the_setup_creates() {
    let home = Home::new();

    home.set_up(&[]);

    assert_eq!(mode(&home.path(CONFIG)), 0o600);
    assert_eq!(mode(&home.path(DATABASE)), 0o600);
    for folder in [
        ".config/statementproof",
        ".local/share/statementproof/personal",
        "StatementProof/statements",
        "StatementProof/exports",
    ] {
        assert_eq!(mode(&home.path(folder)), 0o700, "{folder}");
    }
}

#[test]
fn a_folder_that_others_can_read_is_named_by_every_setup_and_not_changed() {
    let home = Home::new();
    let statements = home.path("it's $(touch pwned)");
    fs::create_dir(&statements).unwrap();
    fs::set_permissions(&statements, Permissions::from_mode(0o750)).unwrap();
    let first = home.set_up(&["--statements", statements.to_str().unwrap()]);
    let second = home.set_up(&[]);

    for output in [first, second] {
        assert_eq!(output.matches("may be able to read").count(), 1, "{output}");
        assert_eq!(mode(&statements), 0o750);
        let advice = output.lines().find(|line| line.starts_with("chmod "));
        let mut shell = std::process::Command::new("/bin/sh");
        shell.args(["-c", advice.unwrap()]);
        assert!(
            shell
                .current_dir(home.folder.path())
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(mode(&statements), 0o700);
        assert!(!home.path("pwned").exists());
        fs::set_permissions(&statements, Permissions::from_mode(0o750)).unwrap();
    }
}

#[test]
fn claude_code_is_connected_for_every_project() {
    let home = Home::with_claude_code(KEEPS_ITS_ARGUMENTS);

    let output = home.set_up(&[]);

    assert!(output.contains("Connected Claude Code."));
    assert_eq!(
        fs::read_to_string(home.path("arguments")).unwrap(),
        format!("mcp add --scope user statementproof -- {PROGRAM} mcp\n")
    );
}

#[test]
fn claude_code_can_refuse_or_be_left_alone() {
    let refusing = Home::with_claude_code(REFUSES);
    let output = refusing.set_up(&[]);
    assert!(output.contains("Claude Code was not changed: statementproof already exists\n"));

    let left_alone = Home::with_claude_code(KEEPS_ITS_ARGUMENTS);
    let output = left_alone.set_up(&["--skip-claude-code"]);
    assert!(!output.contains("Claude Code"));
    assert!(!left_alone.path("arguments").exists());

    assert!(
        Home::new()
            .set_up(&[])
            .contains("Claude Code is not installed.")
    );
}

#[test]
fn another_assistant_gets_the_settings_to_copy() {
    let home = Home::new();
    let link = home.path("bin/statementproof");
    symlink(PROGRAM, &link).unwrap();

    let output = home.set_up(&[]);

    assert_eq!(server(&output), json!({ "command": link, "args": ["mcp"] }));
}

#[test]
fn every_place_can_be_chosen() {
    let home = Home::new();
    let places = ["settings.toml", "in", "out", "database"].map(|name| home.text(name));
    let [config, statements, exports, state] = &places;

    let output = home.set_up(&[
        "--config",
        config,
        "--statements",
        statements,
        "--exports",
        exports,
        "--state",
        state,
    ]);

    let arguments = json!(["mcp", "--config", config]);
    assert_eq!(server(&output)["args"], arguments);
    let configuration = fs::read_to_string(config).unwrap();
    for folder in [statements, exports, state] {
        assert!(Path::new(folder).is_dir());
        assert!(configuration.contains(&format!("{folder:?}")));
    }
    assert!(!home.path("StatementProof").exists() && !home.path(".config").exists());
}

#[test]
fn a_setup_that_cannot_work_writes_no_configuration() {
    let home = Home::new();
    let inside = home.text("StatementProof/statements/exports");

    let problem = home.problem(&["--exports", &inside]);

    assert!(problem.contains("overlap"), "{problem}");
    assert!(!home.path(CONFIG).exists());
    home.set_up(&[]);
}

#[test]
fn folders_named_later_are_refused_instead_of_ignored() {
    let home = Home::new();
    home.set_up(&[]);
    for option in ["--statements", "--exports", "--state"] {
        let problem = home.problem(&[option, "/elsewhere"]);

        assert_eq!(
            problem,
            format!(
                "statementproof: {} already exists. Change the folders in that file\n",
                home.text(CONFIG)
            )
        );
    }
}
