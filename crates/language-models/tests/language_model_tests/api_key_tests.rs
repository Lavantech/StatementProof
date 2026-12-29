use std::fs;

use statementproof_language_models::{ApiKey, UnreadableKey};

use crate::question::{SYNTHETIC_KEY, synthetic_key};

#[test]
fn a_key_stays_out_of_debug_output() {
    let shown = format!("{:?}", synthetic_key());

    assert_eq!(shown, "ApiKey { .. }");
    assert!(!shown.contains(SYNTHETIC_KEY));
}

#[test]
fn a_file_without_one_plain_key_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("key");

    assert_eq!(ApiKey::read(&file), Err(UnreadableKey));
    for content in ["", " \n", "two words", "two\nlines", "schlüssel"] {
        fs::write(&file, content).unwrap();
        assert_eq!(ApiKey::read(&file), Err(UnreadableKey), "{content:?}");
    }
}
