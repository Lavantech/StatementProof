use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::bank_files::BankFiles;

pub(crate) const PROGRAM: &str = env!("CARGO_BIN_EXE_statementproof");
const NO_HOME: &str = "/missing/home";

pub(crate) struct Configured {
    pub(crate) files: BankFiles,
    pub(crate) path: PathBuf,
}

impl Configured {
    pub(crate) fn new(files: BankFiles) -> Self {
        Self::with(files, "")
    }

    pub(crate) fn with(files: BankFiles, more: &str) -> Self {
        let path = files.folder("home", "statementproof.toml");
        fs::write(&path, files.settings("home", more)).unwrap();
        Self { files, path }
    }
}

pub(crate) fn run(arguments: &[&str]) -> Output {
    run_at_home(Path::new(NO_HOME), arguments)
}

pub(crate) fn run_at_home(home: &Path, arguments: &[&str]) -> Output {
    Command::new(PROGRAM)
        .args(arguments)
        .env_clear()
        .env("HOME", home)
        .env("PATH", home.join("bin"))
        .output()
        .unwrap()
}

pub(crate) fn start_problem(command: &str, config: &Path) -> String {
    let output = run(&[command, "--config", config.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    String::from_utf8(output.stderr).unwrap()
}
