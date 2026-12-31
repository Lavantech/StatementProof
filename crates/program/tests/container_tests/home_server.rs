use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tempfile::TempDir;

use crate::http_assistant::HttpAssistant;

const COMPOSE_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../compose.yaml");
const OVERRIDES: &str = "overrides.yaml";
const PORT: &str = "18420";
const LONGEST_START: Duration = Duration::from_secs(60);
const SETTINGS: &str = "\
[workspaces.home]
statements = [\"/statements/home\"]
outbox = \"/exports/home\"
state = \"/state/home\"

[server]
listen = \"0.0.0.0:8420\"
assistant_key_file = \"/settings/assistant-key\"
";
const TWO_PROCESSORS: &str = "\
services:
  statementproof:
    cpus: 2
";

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

pub(crate) struct HomeServer {
    root: TempDir,
    _turn: MutexGuard<'static, ()>,
}

impl HomeServer {
    pub(crate) fn new() -> Self {
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let root = tempfile::tempdir().unwrap();
        for folder in ["statements/home", "exports/home", "state/home", "settings"] {
            fs::create_dir_all(root.path().join(folder)).unwrap();
        }
        let server = Self { root, _turn: turn };
        fs::write(server.folder("settings/statementproof.toml"), SETTINGS).unwrap();
        fs::write(server.folder(OVERRIDES), TWO_PROCESSORS).unwrap();
        server
    }

    pub(crate) fn folder(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    pub(crate) fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        fs::write(self.folder("statements/home").join(name), content).unwrap();
    }

    pub(crate) fn make_key(&self) -> String {
        let key = self.compose(&["run", "--rm", "--no-TTY", "statementproof", "assistant-key"]);
        key.trim().to_owned()
    }

    pub(crate) fn start(&self, key: &str) -> (HttpAssistant, Duration) {
        let address = format!("http://localhost:{PORT}");
        let assistant = HttpAssistant::new(&address, key);
        let started = Instant::now();
        self.compose(&["up", "--detach", "--no-build"]);
        while started.elapsed() < LONGEST_START {
            if is_answered(&address) {
                return (assistant, started.elapsed());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the server did not start: {}", self.compose(&["logs"]));
    }

    pub(crate) fn compose(&self, arguments: &[&str]) -> String {
        let root = fs::metadata(self.root.path()).unwrap();
        let overrides = self.folder(OVERRIDES);
        run(Command::new("docker")
            .args([
                "compose",
                "--project-name",
                "statementproof-container-tests",
            ])
            .args(["--file", COMPOSE_FILE])
            .args([Path::new("--file"), &overrides])
            .args(arguments)
            .env("STATEMENTPROOF_FOLDER", self.root.path())
            .env(
                "STATEMENTPROOF_USER",
                format!("{}:{}", root.uid(), root.gid()),
            )
            .env("STATEMENTPROOF_PORT", PORT))
    }

    pub(crate) fn process_information(&self, file: &str) -> String {
        let container = self.compose(&["ps", "--quiet", "statementproof"]);
        let processes = format!("--pid=container:{}", container.trim());
        let file = format!("/proc/1/{file}");
        run(Command::new("docker").args([
            "run",
            "--rm",
            &processes,
            "busybox:stable",
            "cat",
            &file,
        ]))
    }
}

impl Drop for HomeServer {
    fn drop(&mut self) {
        self.compose(&["down", "--timeout", "10"]);
    }
}

fn is_answered(address: &str) -> bool {
    let without_a_key = ureq::get(format!("{address}/mcp")).call();
    matches!(without_a_key, Err(ureq::Error::StatusCode(401)))
}

fn run(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
