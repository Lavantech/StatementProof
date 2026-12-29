use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use statementproof_review_server::{OwnerPassword, PasswordProblem};
use tempfile::TempDir;

use crate::browser::{PASSWORD, choose};

const NEXT: &str = "the next synthetic password";

fn password_file() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("password");
    (folder, file)
}

#[test]
fn a_chosen_password_is_kept_only_as_a_hash() {
    let (_folder, file) = password_file();
    assert_eq!(
        OwnerPassword::read(&file).unwrap_err(),
        PasswordProblem::NotChosenYet
    );

    choose(&file, &[PASSWORD, PASSWORD]).unwrap();

    let written = fs::read_to_string(&file).unwrap();
    assert!(written.starts_with("$argon2id$"));
    assert!(!written.contains(PASSWORD));
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let password = OwnerPassword::read(&file).unwrap();
    assert!(password.is(PASSWORD));
    assert!(!password.is(NEXT));
    assert_eq!(format!("{password:?}"), "OwnerPassword { .. }");
}

#[test]
fn a_new_password_needs_the_current_one() {
    let (_folder, file) = password_file();
    choose(&file, &[PASSWORD, PASSWORD]).unwrap();

    assert_eq!(
        choose(&file, &[NEXT, NEXT, NEXT]),
        Err(PasswordProblem::WrongPassword)
    );
    assert!(OwnerPassword::read(&file).unwrap().is(PASSWORD));

    choose(&file, &[PASSWORD, NEXT, NEXT]).unwrap();
    assert!(OwnerPassword::read(&file).unwrap().is(NEXT));
}

#[test]
fn an_unclear_or_short_password_is_not_saved() {
    let (_folder, file) = password_file();
    for (typed, problem) in [
        (vec!["eleven char"], PasswordProblem::TooShort),
        (vec![PASSWORD, NEXT], PasswordProblem::NotRepeated),
        (vec![], PasswordProblem::TerminalUnavailable),
    ] {
        assert_eq!(choose(&file, &typed), Err(problem));
        assert!(!file.exists());
    }

    assert_eq!(choose(&file, &["twelve chars", "twelve chars"]), Ok(()));
}

#[test]
fn a_file_that_holds_something_else_is_never_replaced() {
    let (folder, file) = password_file();
    fs::write(&file, "notes").unwrap();

    assert_eq!(
        choose(&file, &[PASSWORD, PASSWORD]),
        Err(PasswordProblem::FileUnusable)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "notes");
    assert_eq!(
        OwnerPassword::read(folder.path()).unwrap_err(),
        PasswordProblem::FileUnusable
    );
    assert_eq!(
        choose(
            &folder.path().join("missing/password"),
            &[PASSWORD, PASSWORD]
        ),
        Err(PasswordProblem::FileUnusable)
    );
}

#[test]
fn each_problem_says_what_to_do() {
    for (problem, text) in [
        (
            PasswordProblem::NotChosenYet,
            "choose a password first with: statementproof password",
        ),
        (
            PasswordProblem::FileUnusable,
            "the password file cannot be used",
        ),
        (
            PasswordProblem::TerminalUnavailable,
            "a password can only be typed in a terminal",
        ),
        (
            PasswordProblem::WrongPassword,
            "that is not the current password",
        ),
        (
            PasswordProblem::TooShort,
            "the password needs at least 12 characters",
        ),
        (PasswordProblem::NotRepeated, "the two passwords differ"),
    ] {
        assert_eq!(problem.to_string(), text);
    }
}
