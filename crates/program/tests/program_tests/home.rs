use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::{TempDir, tempdir};
use tokio::process::Command;

use crate::program::{PROGRAM, run_at_home};
use crate::synthetic_statement::pdf_of;

pub(crate) const CONFIG: &str = ".config/statementproof/config.toml";

pub(crate) struct Home {
    folder: TempDir,
}

impl Home {
    pub(crate) fn new() -> Self {
        let folder = tempdir().unwrap();
        fs::create_dir(folder.path().join("bin")).unwrap();
        Self { folder }
    }

    pub(crate) fn with_claude_code(script: &str) -> Self {
        Self::with_program("claude", script)
    }

    pub(crate) fn with_program(name: &str, script: &str) -> Self {
        let home = Self::new();
        let program = home.path("bin").join(name);
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(program, Permissions::from_mode(0o755)).unwrap();
        home
    }

    pub(crate) fn folder(&self) -> &Path {
        self.folder.path()
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.folder().join(name)
    }

    pub(crate) fn text(&self, name: &str) -> String {
        self.path(name).to_str().unwrap().to_owned()
    }

    pub(crate) fn configure(&self, exports: &Path) {
        let state = self.path("state");
        fs::create_dir_all(&state).unwrap();
        fs::set_permissions(&state, Permissions::from_mode(0o700)).unwrap();
        fs::create_dir_all(self.path(CONFIG).parent().unwrap()).unwrap();
        let settings = format!("outbox = {exports:?}\nstate = {state:?}\n");
        fs::write(self.path(CONFIG), settings).unwrap();
    }

    pub(crate) fn run(&self, command: &str, options: &[&str]) -> Output {
        run_at_home(self.folder(), &[&[command], options].concat())
    }

    pub(crate) fn output(&self, command: &str, options: &[&str]) -> String {
        let output = self.run(command, options);
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    pub(crate) fn problem(&self, command: &str, options: &[&str]) -> String {
        let output = self.run(command, options);
        assert_eq!(output.status.code(), Some(1));
        String::from_utf8(output.stderr).unwrap()
    }

    pub(crate) fn add_statement(&self) {
        let downloads = self.path("Downloads/statements");
        fs::create_dir_all(&downloads).unwrap();
        fs::write(downloads.join("one.pdf"), pdf_of(0)).unwrap();
    }

    pub(crate) fn assistant(&self) -> Command {
        let mut command = Command::new(PROGRAM);
        command.arg("mcp").env_clear().env("HOME", self.folder());
        command
    }
}
