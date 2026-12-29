use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use statementproof_review_server::choose_password;
use tempfile::TempDir;

use crate::http_assistant::HttpAssistant;

const COMPOSE_FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../compose.yaml");
const PORT: &str = "18420";
const LONGEST_START: Duration = Duration::from_secs(60);
const SETTINGS: &str = "\
[workspaces.home]
statements = [\"/statements/home\"]
outbox = \"/exports/home\"
state = \"/state/home\"

[review]
password_file = \"/settings/review-password\"

[server]
listen = \"0.0.0.0:8420\"
assistant_key_file = \"/settings/assistant-key\"
";
const LIMITS: &str = "services: { statementproof: { cpus: 2 } }";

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
        fs::write(root.path().join("settings/statementproof.toml"), SETTINGS).unwrap();
        fs::write(root.path().join("limits.yaml"), LIMITS).unwrap();
        let password = root.path().join("settings/review-password");
        choose_password(&password, |_| Ok("synthetic owner password".to_owned())).unwrap();
        Self { root, _turn: turn }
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
        let assistant = HttpAssistant::new(&format!("http://localhost:{PORT}"), key);
        let started = Instant::now();
        self.compose(&["up", "--detach", "--no-build"]);
        while started.elapsed() < LONGEST_START {
            if assistant
                .open("/sign-in")
                .is_ok_and(|page| page.status() == 200)
            {
                return (assistant, started.elapsed());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the server did not start: {}", self.compose(&["logs"]));
    }

    pub(crate) fn compose(&self, arguments: &[&str]) -> String {
        let root = fs::metadata(self.root.path()).unwrap();
        let limits = self.folder("limits.yaml");
        run(Command::new("docker")
            .args([
                "compose",
                "--project-name",
                "statementproof-container-tests",
            ])
            .args(["--file", COMPOSE_FILE])
            .args([Path::new("--file"), &limits])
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

fn run(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
