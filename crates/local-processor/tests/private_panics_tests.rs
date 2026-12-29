use std::env;
use std::process::Command;

use syncengine_local_processor::hide_panic_messages;

const INNER_RUN: &str = "SYNCENGINE_TEST_PANIC";

#[test]
fn a_panic_says_where_it_happened_and_not_what_it_was_reading() {
    if env::var_os(INNER_RUN).is_some() {
        hide_panic_messages();
        panic!("SYNTHETIC MERCHANT");
    }

    let output = Command::new(env::current_exe().unwrap())
        .arg("--nocapture")
        .env(INNER_RUN, "1")
        .output()
        .unwrap();

    let printed = [output.stdout, output.stderr].concat();
    let printed = String::from_utf8(printed).unwrap();
    assert!(printed.contains("an internal error happened at"));
    assert!(printed.contains("private_panics_tests.rs:"));
    assert!(!printed.contains("SYNTHETIC MERCHANT"));
}
