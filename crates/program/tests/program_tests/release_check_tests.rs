use std::fs;
use std::process::{Command, Output};

use tempfile::{TempDir, tempdir};

const SCRIPT: &str = include_str!("../../../../scripts/check_release.sh");
const VERSION: &str = "[workspace.package]\nversion = \"1.2.0\"\n";
const CHANGELOG: &str = "\
# Changelog

## [Unreleased]

## [1.2.0] - 2026-02-28

### Added

- A new thing.

## [1.1.0] - 2026-01-31

- An old thing.

[1.2.0]: https://example.com/1.2.0
";

struct Release {
    folder: TempDir,
}

impl Release {
    fn new(version: &str, changelog: &str) -> Self {
        let release = Self {
            folder: tempdir().unwrap(),
        };
        let folder = release.folder.path();
        fs::create_dir(folder.join("scripts")).unwrap();
        fs::write(folder.join("scripts/check_release.sh"), SCRIPT).unwrap();
        fs::write(folder.join("Cargo.toml"), version).unwrap();
        fs::write(folder.join("CHANGELOG.md"), changelog).unwrap();
        release.git(&["init", "--quiet"]);
        release.commit();
        release.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        release
    }

    fn git(&self, arguments: &[&str]) {
        let done = Command::new("git")
            .args([
                "-c",
                "user.name=Synthetic",
                "-c",
                "user.email=none@example.com",
            ])
            .args(["-c", "commit.gpgSign=false", "-c", "tag.gpgSign=false"])
            .args(arguments)
            .current_dir(self.folder.path())
            .output();
        assert!(done.unwrap().status.success());
    }

    fn commit(&self) {
        self.git(&["add", "."]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", "Release"]);
    }

    fn check(&self, tag: &[&str]) -> Output {
        Command::new("sh")
            .arg("scripts/check_release.sh")
            .args(tag)
            .current_dir(self.folder.path())
            .output()
            .unwrap()
    }

    fn problem(&self, tag: &str) -> String {
        let output = self.check(&[tag]);
        assert_eq!(output.status.code(), Some(1), "{tag}");
        assert_eq!(output.stdout, b"");
        String::from_utf8(output.stderr).unwrap()
    }
}

fn notes(output: Output) -> String {
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_release_that_is_ready_prints_its_notes() {
    let release = Release::new(VERSION, CHANGELOG);

    let before_the_tag = notes(release.check(&["v1.2.0"]));
    release.git(&[
        "tag",
        "--annotate",
        "v1.2.0",
        "--message",
        "StatementProof 1.2.0",
    ]);
    let with_the_tag = notes(release.check(&["v1.2.0"]));

    assert_eq!(before_the_tag.trim(), "### Added\n\n- A new thing.");
    assert_eq!(with_the_tag, before_the_tag);
}

#[test]
fn a_candidate_has_its_own_version_and_notes() {
    let release = Release::new(
        &VERSION.replace("1.2.0", "1.2.0-rc.1"),
        &CHANGELOG.replace("[1.2.0] -", "[1.2.0-rc.1] -"),
    );

    assert!(notes(release.check(&["v1.2.0-rc.1"])).contains("A new thing."));
    assert!(
        release
            .problem("v1.2.0")
            .contains("Cargo.toml has the version 1.2.0-rc.1")
    );
}

#[test]
fn a_wrong_tag_is_refused() {
    let release = Release::new(VERSION, CHANGELOG);
    for tag in [
        "1.2.0",
        "v1.2",
        "v01.2.0",
        "v1.2.0-beta",
        "v1.2.0-rc.0",
        "release",
    ] {
        let expected = format!("error: {tag} is not a version tag");
        assert!(release.problem(tag).starts_with(&expected));
    }
}

#[test]
fn another_version_in_the_program_is_refused() {
    let release = Release::new(VERSION, CHANGELOG);

    assert_eq!(
        release.problem("v1.1.0"),
        "error: Cargo.toml has the version 1.2.0, not 1.1.0\n"
    );
}

#[test]
fn a_changelog_without_the_version_a_date_or_any_text_is_refused() {
    let without_date = CHANGELOG.replace("[1.2.0] - 2026-02-28", "[1.2.0]");
    let without_text = CHANGELOG.replace("### Added\n\n- A new thing.\n", "");
    for (changelog, problem) in [
        ("# Changelog\n", "no heading with 1.2.0 and a date"),
        (without_date.as_str(), "no heading with 1.2.0 and a date"),
        (without_text.as_str(), "says nothing about 1.2.0"),
    ] {
        let release = Release::new(VERSION, changelog);
        assert!(release.problem("v1.2.0").contains(problem), "{changelog}");
    }
}

#[test]
fn a_revision_that_is_not_on_main_is_refused() {
    let release = Release::new(VERSION, CHANGELOG);
    release.commit();

    assert!(release.problem("v1.2.0").contains("not on the main branch"));
}

#[test]
fn a_tag_without_a_message_or_on_another_revision_is_refused() {
    let release = Release::new(VERSION, CHANGELOG);
    release.git(&["tag", "v1.2.0"]);
    assert!(release.problem("v1.2.0").contains("v1.2.0 has no message"));

    release.git(&[
        "tag",
        "--force",
        "--annotate",
        "v1.2.0",
        "--message",
        "Release",
    ]);
    release.commit();
    release.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    assert!(release.problem("v1.2.0").contains("names another revision"));
}

#[test]
fn without_a_tag_the_unreleased_changes_are_printed() {
    let nothing_new = Release::new(VERSION, CHANGELOG);
    assert_eq!(nothing_new.check(&[]).status.code(), Some(1));

    let changelog = CHANGELOG.replace("[Unreleased]\n", "[Unreleased]\n\n- Not out yet.\n");
    let release = Release::new(VERSION, &changelog);
    assert_eq!(notes(release.check(&[])).trim(), "- Not out yet.");
}
