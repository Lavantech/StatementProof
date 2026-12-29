use crate::program::run;

#[test]
fn the_program_explains_its_commands() {
    let output = run(&["--help"]);

    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("Turns bank statements into verified OFX files"));
    for command in ["mcp", "review", "serve", "password", "assistant-key"] {
        assert!(help.contains(command));
        assert_eq!(run(&[command]).status.code(), Some(2));
    }
    assert_eq!(run(&["approve"]).status.code(), Some(2));
}

#[test]
fn the_program_names_its_version() {
    let output = run(&["--version"]);

    let expected = format!("statementproof {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}
