use crate::program::run;

#[test]
fn the_program_explains_its_commands() {
    let output = run(&["--help"]);

    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("Turns bank statements into verified files for your budget program"));
    for command in ["setup", "mcp", "serve", "assistant-key", "measure-model"] {
        assert!(help.contains(command));
    }
    for unknown in ["approve", "review", "password"] {
        assert_eq!(run(&[unknown]).status.code(), Some(2));
    }
}

#[test]
fn the_program_names_its_version() {
    let output = run(&["--version"]);

    let expected = format!("statementproof {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}

#[test]
fn a_command_without_a_configuration_names_the_one_that_creates_it() {
    for command in ["mcp", "serve", "assistant-key"] {
        let output = run(&[command]);

        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            "statementproof: there is no configuration at \
            /missing/home/.config/statementproof/config.toml. \
            Create one with: statementproof setup\n"
        );
    }
}
