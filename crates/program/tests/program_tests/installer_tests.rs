use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::{TempDir, tempdir};

const INSTALLER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/install.sh");
const SYSTEM_PATH: &str = "/usr/bin:/bin:/usr/sbin:/sbin";
const MAC: &str = "Darwin arm64";
const MAC_ARCHIVE: &str = "statementproof-aarch64-apple-darwin.tar.gz";

struct Installation {
    root: TempDir,
}

impl Installation {
    fn on(system: &str, archive: &str) -> Self {
        let installation = Self {
            root: tempdir().unwrap(),
        };
        for folder in ["home", "tools", "temporary", "release", "content/licenses"] {
            fs::create_dir_all(installation.path(folder)).unwrap();
        }
        let (kernel, machine) = system.split_once(' ').unwrap();
        installation.write_tool(
            "tools/uname",
            &format!("case $1 in -s) echo {kernel} ;; -m) echo {machine} ;; esac"),
        );
        installation.publish(archive, "first");
        installation
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn program(&self) -> PathBuf {
        self.path("home/.local/bin/statementproof")
    }

    fn write_tool(&self, name: &str, script: &str) {
        let tool = self.path(name);
        fs::write(&tool, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(tool, Permissions::from_mode(0o755)).unwrap();
    }

    fn publish(&self, archive: &str, version: &str) {
        self.write_tool("content/statementproof", &format!("echo {version}"));
        fs::write(self.path("content/licenses/LIBRARIES.txt"), version).unwrap();
        self.in_release(&format!(
            "tar -czf {archive} -C ../content licenses statementproof\n\
            shasum -a 256 {archive} >SHA256SUMS"
        ));
    }

    fn in_release(&self, script: &str) {
        let mut shell = Command::new("sh");
        shell.args(["-c", script]).current_dir(self.path("release"));
        assert!(shell.status().unwrap().success());
    }

    fn install_with(&self, search_path: &str) -> Output {
        Command::new("/bin/sh")
            .arg(INSTALLER)
            .env_clear()
            .env("HOME", self.path("home"))
            .env("PATH", search_path)
            .env("TMPDIR", self.path("temporary"))
            .env(
                "STATEMENTPROOF_RELEASE",
                format!("file://{}", self.path("release").display()),
            )
            .output()
            .unwrap()
    }

    fn install(&self) -> Output {
        self.install_with(&format!("{}:{SYSTEM_PATH}", self.path("tools").display()))
    }

    fn assert_nothing_is_installed(&self, output: &Output, reason: &str) {
        let problem = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{problem}");
        assert!(problem.contains(reason), "{problem}");
        assert!(problem.ends_with("Nothing was installed.\n"), "{problem}");
        assert!(is_empty(&self.path("home")));
        assert!(is_empty(&self.path("temporary")));
    }
}

fn is_empty(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().next().is_none()
}

#[test]
fn every_supported_system_gets_its_own_program_with_the_licenses() {
    for (system, archive) in [
        (MAC, MAC_ARCHIVE),
        ("Darwin x86_64", "statementproof-x86_64-apple-darwin.tar.gz"),
        (
            "Linux aarch64",
            "statementproof-aarch64-unknown-linux-musl.tar.gz",
        ),
        (
            "Linux arm64",
            "statementproof-aarch64-unknown-linux-musl.tar.gz",
        ),
        (
            "Linux x86_64",
            "statementproof-x86_64-unknown-linux-musl.tar.gz",
        ),
    ] {
        let installation = Installation::on(system, archive);

        let output = installation.install();

        assert!(output.status.success(), "{system}: {output:?}");
        let installed = Command::new(installation.program()).output().unwrap();
        assert_eq!(installed.stdout, b"first\n");
        let licenses = installation.path("home/.local/share/doc/statementproof/LIBRARIES.txt");
        assert_eq!(fs::read_to_string(licenses).unwrap(), "first");
        assert!(is_empty(&installation.path("temporary")));
    }
}

#[test]
fn the_next_command_works_as_it_is_shown() {
    let installation = Installation::on(MAC, MAC_ARCHIVE);
    let programs = installation.path("home/.local/bin");
    let without = format!("{}:{SYSTEM_PATH}", installation.path("tools").display());
    let with = format!("{without}:{}", programs.display());

    for (search_path, command) in [
        (without, "~/.local/bin/statementproof setup"),
        (with, "statementproof setup"),
    ] {
        let output = installation.install_with(&search_path);
        let shown = String::from_utf8(output.stdout).unwrap();
        assert_eq!(shown.lines().last(), Some(command));

        let mut shell = Command::new("sh");
        shell.args(["-c", command]).env("PATH", search_path);
        shell.env("HOME", installation.path("home"));
        assert_eq!(shell.output().unwrap().stdout, b"first\n");
    }
}

#[test]
fn installing_again_brings_the_newest_program() {
    let installation = Installation::on(MAC, MAC_ARCHIVE);
    assert!(installation.install().status.success());
    installation.publish(MAC_ARCHIVE, "second");

    assert!(installation.install().status.success());

    let installed = Command::new(installation.program()).output().unwrap();
    assert_eq!(installed.stdout, b"second\n");
    let programs = fs::read_dir(installation.path("home/.local/bin")).unwrap();
    assert_eq!(programs.count(), 1);
}

#[test]
fn a_program_that_differs_from_its_checksum_is_not_installed() {
    let installation = Installation::on(MAC, MAC_ARCHIVE);
    installation.in_release(&format!("printf x >>{MAC_ARCHIVE}"));

    let output = installation.install();

    let reason = format!("{MAC_ARCHIVE} differs from its checksum");
    installation.assert_nothing_is_installed(&output, &reason);
}

#[test]
fn a_program_without_a_checksum_is_not_installed() {
    let installation = Installation::on(MAC, MAC_ARCHIVE);
    installation.in_release("sed 's/aarch64/x86_64/' SHA256SUMS >other && mv other SHA256SUMS");

    let output = installation.install();

    let reason = format!("the release has no checksum for {MAC_ARCHIVE}");
    installation.assert_nothing_is_installed(&output, &reason);
}

#[test]
fn a_computer_that_cannot_check_the_download_installs_nothing() {
    let installation = Installation::on(MAC, MAC_ARCHIVE);
    for tool in [
        "cat", "cp", "curl", "grep", "gzip", "mkdir", "mktemp", "mv", "rm", "tar",
    ] {
        let found = SYSTEM_PATH
            .split(':')
            .map(|folder| Path::new(folder).join(tool));
        let found = found.filter(|path| path.exists()).next().unwrap();
        symlink(found, installation.path("tools").join(tool)).unwrap();
    }

    let output = installation.install_with(installation.path("tools").to_str().unwrap());

    let reason = "sha256sum and shasum are missing";
    installation.assert_nothing_is_installed(&output, reason);
}

#[test]
fn an_unknown_system_and_a_missing_release_are_named() {
    let installation = Installation::on("Linux riscv64", MAC_ARCHIVE);
    let reason = "there is no ready-made program for Linux on riscv64";
    installation.assert_nothing_is_installed(&installation.install(), reason);

    let installation = Installation::on(MAC, MAC_ARCHIVE);
    installation.in_release(&format!("rm {MAC_ARCHIVE}"));
    let reason = format!("{MAC_ARCHIVE} cannot be downloaded");
    installation.assert_nothing_is_installed(&installation.install(), &reason);
}
