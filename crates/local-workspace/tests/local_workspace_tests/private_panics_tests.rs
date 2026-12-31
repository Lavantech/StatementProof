use std::env;
use std::process::{Command, Stdio};

use statementproof_local_workspace::hide_panic_messages;

const INNER_RUN: &str = "STATEMENTPROOF_TEST_PANIC";

fn inner_run() -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command
        .args(["--nocapture", "a_panic_says"])
        .env(INNER_RUN, "1");
    command
}

#[test]
fn a_panic_does_not_stop_the_program_when_nobody_reads_its_errors() {
    let mut child = inner_run()
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stderr.take());

    let failed_test = Some(101);
    assert_eq!(child.wait().unwrap().code(), failed_test);
}

#[test]
fn a_panic_says_where_it_happened_and_not_what_it_was_reading() {
    if env::var_os(INNER_RUN).is_some() {
        hide_panic_messages();
        panic!("SYNTHETIC MERCHANT");
    }

    let output = inner_run().output().unwrap();

    let printed = [output.stdout, output.stderr].concat();
    let printed = String::from_utf8(printed).unwrap();
    assert!(printed.contains("an internal error happened at"));
    assert!(printed.contains("private_panics_tests.rs:"));
    assert!(!printed.contains("SYNTHETIC MERCHANT"));
}
