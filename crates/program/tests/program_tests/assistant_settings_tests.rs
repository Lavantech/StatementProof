use std::fs::{self, Permissions};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::PathBuf;

use crate::home::Home;
use crate::program::PROGRAM;

const CLAUDE_DESKTOP: &str = if cfg!(target_os = "macos") {
    "Library/Application Support/Claude/claude_desktop_config.json"
} else {
    ".config/Claude/claude_desktop_config.json"
};
const CODEX: &str = ".codex/config.toml";

fn home_with(file: &str, settings: &str) -> (Home, PathBuf) {
    let home = Home::new();
    let file = home.path(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, settings).unwrap();
    (home, file)
}

fn after_setup(file: &str, settings: &str) -> String {
    let (home, file) = home_with(file, settings);
    let output = home.output("setup", &[]);
    assert_eq!(output.matches("Connected ").count(), 1, "{output}");
    fs::read_to_string(file).unwrap()
}

#[test]
fn claude_desktop_is_connected_and_its_other_settings_stay_as_they_are() {
    let before = r#"{
    "scale":   1.50,
    "mcpServers": {
        "files": { "command": "npx", "args": ["-y"] }
    },
    "bigNumber": 12345678901234567890123, "a": null
}
"#;
    let ours = format!(
        r#"["-y"] }},
        "statementproof": {{
            "command": "{PROGRAM}",
            "args": ["mcp"]
        }}
"#
    );

    assert_eq!(
        after_setup(CLAUDE_DESKTOP, before),
        before.replace("[\"-y\"] }\n", &ours)
    );
}

#[test]
fn codex_is_connected_and_its_other_settings_and_comments_stay_as_they_are() {
    let before = "# mine\nmodel   = 'strong'\n\n[mcp_servers.files] # files\ncommand = \"npx\"\n\n\
        [projects.\"/work\"]\ntrust_level = \"trusted\"\n";
    let ours = format!(
        "\n[mcp_servers.statementproof]\ncommand = \"{PROGRAM}\"\nargs = [\"mcp\"]\n\
        tool_timeout_sec = 600\n\n[projects"
    );

    assert_eq!(
        after_setup(CODEX, before),
        before.replace("\n[projects", &ours)
    );
}

#[test]
fn an_assistant_without_a_settings_file_gets_one() {
    for (file, start) in [
        (CLAUDE_DESKTOP, "{\n  \"mcpServers\": {\n"),
        (CODEX, "[mcp_servers.statementproof]\n"),
    ] {
        let (home, file) = home_with(file, "");
        fs::remove_file(&file).unwrap();

        home.output("setup", &[]);

        let settings = fs::read_to_string(&file).unwrap();
        assert!(settings.starts_with(start), "{settings}");
        assert_eq!(file.metadata().unwrap().mode() & 0o777, 0o600);
    }
}

#[test]
fn an_older_connection_gets_the_new_command_and_keeps_what_the_owner_added() {
    let old = r#"{"mcpServers":{"statementproof":{"command":"/old","args":[],"env":{"A":"1"}}}}"#;
    let new = format!(
        r#"{{"mcpServers":{{"statementproof":{{"command":"{PROGRAM}","args":["mcp"],"env":{{"A":"1"}}}}}}}}"#
    );
    assert_eq!(after_setup(CLAUDE_DESKTOP, old), new);

    let old = "[mcp_servers.statementproof]\ntool_timeout_sec = 90\ncommand = \"/old\"\n";
    let new = format!(
        "[mcp_servers.statementproof]\ntool_timeout_sec = 90\ncommand = \"{PROGRAM}\"\n\
        args = [\"mcp\"]\n"
    );
    assert_eq!(after_setup(CODEX, old), new);
}

#[test]
fn a_second_setup_does_not_write_the_settings_again() {
    for file in [CLAUDE_DESKTOP, CODEX] {
        let (home, file) = home_with(file, "");
        home.output("setup", &[]);
        let first = file.metadata().unwrap().ino();

        let output = home.output("setup", &[]);

        assert!(output.contains("Connected "), "{output}");
        assert_eq!(file.metadata().unwrap().ino(), first);
    }
}

#[test]
fn a_linked_settings_file_stays_a_link_and_keeps_its_permissions() {
    for file in [CLAUDE_DESKTOP, CODEX] {
        let (home, link) = home_with(file, "");
        fs::remove_file(&link).unwrap();
        let real_file = home.path("own-settings");
        fs::write(&real_file, "").unwrap();
        fs::set_permissions(&real_file, Permissions::from_mode(0o640)).unwrap();
        symlink(&real_file, &link).unwrap();

        home.output("setup", &[]);

        assert!(link.is_symlink());
        assert_eq!(real_file.metadata().unwrap().mode() & 0o777, 0o640);
        let settings = fs::read_to_string(&real_file).unwrap();
        assert!(settings.contains("statementproof"));
    }
}

#[test]
fn settings_that_cannot_be_understood_are_named_and_not_changed() {
    for (file, settings, name) in [
        (CLAUDE_DESKTOP, "{ \"mcpServers\": ", "Claude Desktop"),
        (CLAUDE_DESKTOP, "[]", "Claude Desktop"),
        (CLAUDE_DESKTOP, "{ \"mcpServers\": [] }", "Claude Desktop"),
        (CODEX, "[mcp_servers", "Codex"),
        (CODEX, "mcp_servers = 1", "Codex"),
        (CODEX, "mcp_servers.statementproof = 1", "Codex"),
    ] {
        let (home, file) = home_with(file, settings);

        let output = home.output("setup", &[]);

        let refusal = format!("Did not change {name}");
        assert!(output.contains(&refusal), "{settings}: {output}");
        assert_eq!(fs::read_to_string(file).unwrap(), settings);
    }
}

#[test]
fn a_settings_file_that_cannot_be_read_is_named() {
    for file in [CLAUDE_DESKTOP, CODEX] {
        let (home, file) = home_with(file, "");
        fs::write(&file, b"\xff").unwrap();

        assert!(home.output("setup", &[]).contains("Did not change "));

        assert_eq!(fs::read(file).unwrap(), b"\xff");
    }
}

#[test]
fn an_assistant_that_is_missing_or_skipped_is_left_alone() {
    let missing = Home::new().output("setup", &[]);
    assert!(missing.contains("Did not find Claude Desktop.\n"));
    assert!(missing.contains("Did not find Codex and the ChatGPT desktop app.\n"));

    for (file, name) in [(CLAUDE_DESKTOP, "claude-desktop"), (CODEX, "codex")] {
        let (home, file) = home_with(file, "");
        let output = home.output("setup", &["--skip", name]);
        assert!(!output.contains("Connected "), "{output}");
        assert_eq!(output.matches("Did not find ").count(), 2, "{output}");
        assert_eq!(fs::read_to_string(file).unwrap(), "");
    }
}
