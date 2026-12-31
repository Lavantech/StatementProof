use crate::program::run;

#[test]
fn the_program_explains_its_commands() {
    let output = run(&["--help"]);

    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("Turns bank statements into verified files for your budget program"));
    for command in [
        "setup",
        "mcp",
        "folders",
        "serve",
        "assistant-key",
        "measure-model",
    ] {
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
fn a_command_that_cannot_create_its_folders_names_the_folder() {
    for command in ["mcp", "serve", "assistant-key", "folders"] {
        let output = run(&[command]);

        assert_eq!(output.status.code(), Some(1));
        let problem = String::from_utf8(output.stderr).unwrap();
        let expected = "statementproof: cannot create the folder /missing/home/";
        assert!(problem.starts_with(expected), "{problem}");
    }
}
