use std::fs;

use statementproof_mcp_server::{AssistantKey, KeyProblem, make_assistant_key};

#[test]
fn a_key_is_shown_once_and_kept_only_as_a_hash() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("assistant-key");

    let key = make_assistant_key(&file).unwrap();

    assert_eq!(key.len(), 64);
    assert!(!fs::read_to_string(&file).unwrap().contains(&key));
    let kept = AssistantKey::read(&file).unwrap();
    assert!(kept.is(&key));
    assert!(!kept.is("") && !kept.is(&key[1..]));
    assert!(!kept.is(&fs::read_to_string(&file).unwrap()));
    assert_eq!(format!("{kept:?}"), "AssistantKey { .. }");
}

#[test]
fn a_new_key_replaces_the_earlier_one() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("assistant-key");
    let earlier = make_assistant_key(&file).unwrap();

    let key = make_assistant_key(&file).unwrap();

    assert_ne!(key, earlier);
    let kept = AssistantKey::read(&file).unwrap();
    assert!(kept.is(&key) && !kept.is(&earlier));
}

#[test]
fn a_file_without_a_key_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("assistant-key");
    assert_eq!(
        AssistantKey::read(&file).unwrap_err(),
        KeyProblem::NotMadeYet
    );
    assert_eq!(
        AssistantKey::read(folder.path()).unwrap_err(),
        KeyProblem::FileUnusable
    );
    for content in ["", "a key", "00ff"] {
        fs::write(&file, content).unwrap();
        assert_eq!(
            AssistantKey::read(&file).unwrap_err(),
            KeyProblem::FileUnusable
        );
    }
    assert_eq!(
        make_assistant_key(&folder.path().join("missing/assistant-key")),
        Err(KeyProblem::FileUnusable)
    );
}

#[test]
fn each_key_problem_says_what_to_do() {
    for (problem, text) in [
        (
            KeyProblem::NotMadeYet,
            "make a key first with: statementproof assistant-key",
        ),
        (
            KeyProblem::FileUnusable,
            "the key file of the assistant cannot be used",
        ),
        (
            KeyProblem::NoRandomNumbers,
            "this computer gave no random numbers for a key",
        ),
    ] {
        assert_eq!(problem.to_string(), text);
    }
}
