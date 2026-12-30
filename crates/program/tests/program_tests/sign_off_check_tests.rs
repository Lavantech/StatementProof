use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::tempdir;

use crate::git::git;

const SCRIPT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../scripts/check_sign_off.sh"
);

fn check(folder: &Path, arguments: &[&str]) -> Output {
    Command::new("sh")
        .arg(SCRIPT)
        .args(arguments)
        .current_dir(folder)
        .output()
        .unwrap()
}

#[test]
fn a_message_needs_a_sign_off_at_its_end() {
    let folder = tempdir().unwrap();
    let sign_off = "Signed-off-by: Synthetic <none@example.com>";
    for (message, is_signed_off) in [
        (format!("Add a thing\n\n{sign_off}\n"), true),
        (format!("Add\n\n---\nMore\n\n{sign_off}\n# A hint\n"), true),
        ("Add a thing\n".to_owned(), false),
        (format!("Add a thing\n\n{sign_off}\n\nMore text\n"), false),
        (format!("Add a thing\n\n# {sign_off}\n"), false),
        (
            "Add a thing\n\nSigned-off-by: Synthetic\n".to_owned(),
            false,
        ),
    ] {
        fs::write(folder.path().join("message"), &message).unwrap();

        let output = check(folder.path(), &["--message", "message"]);

        assert_eq!(output.status.success(), is_signed_off, "{message}");
    }
}

#[test]
fn every_commit_that_is_not_on_the_base_branch_needs_a_sign_off() {
    let folder = tempdir().unwrap();
    let folder = folder.path();
    let commit = |message, options: &[&str]| {
        let commit = ["commit", "--quiet", "--allow-empty", "--message", message];
        git(folder, &[&commit, options].concat());
    };
    git(folder, &["init", "--quiet", "--initial-branch=main"]);
    commit("Old commit", &[]);
    git(folder, &["switch", "--quiet", "--create", "branch"]);
    commit("Signed commit", &["--signoff"]);
    assert!(check(folder, &["main"]).status.success());

    commit("Unsigned commit", &[]);
    commit("Last commit", &["--signoff"]);

    let output = check(folder, &["main"]);
    let problem = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(problem.contains(" Unsigned commit\n"), "{problem}");
    assert!(!problem.contains("Old commit"), "{problem}");
    assert!(!problem.contains("Signed commit"), "{problem}");
    assert!(
        problem.ends_with("git rebase --signoff main\n"),
        "{problem}"
    );
}
