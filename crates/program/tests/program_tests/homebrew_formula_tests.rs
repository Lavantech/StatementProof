use std::io::Write;
use std::process::{Command, Output, Stdio};

const SCRIPT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../scripts/write_homebrew_formula.sh"
);
const SYSTEMS: [&str; 4] = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-musl",
    "x86_64-unknown-linux-musl",
];

fn formula(checksums: &str) -> Output {
    let mut script = Command::new("sh")
        .args([SCRIPT, "1.2.0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = script.stdin.take().unwrap();
    input.write_all(checksums.as_bytes()).unwrap();
    drop(input);
    script.wait_with_output().unwrap()
}

fn checksum(system: usize) -> String {
    format!("a{system}").repeat(32)
}

fn checksums(systems: impl Iterator<Item = usize>) -> String {
    let lines = systems.map(|system| {
        format!(
            "{}  statementproof-{}.tar.gz\n",
            checksum(system),
            SYSTEMS[system]
        )
    });
    lines.collect()
}

#[test]
fn the_formula_downloads_each_program_and_compares_its_checksum() {
    let output = formula(&checksums(0..SYSTEMS.len()));

    assert!(output.status.success(), "{output:?}");
    let formula = String::from_utf8(output.stdout).unwrap();
    let page = "https://github.com/Lavantech/StatementProof/releases/download/v1.2.0";
    for (position, system) in SYSTEMS.iter().enumerate() {
        let download = format!(
            "      url \"{page}/statementproof-{system}.tar.gz\"\n      sha256 \"{}\"\n",
            checksum(position)
        );
        assert!(formula.contains(&download), "{formula}");
    }
}

#[test]
fn a_release_without_every_program_gives_no_formula() {
    for (missing, system) in SYSTEMS.iter().enumerate() {
        let output = formula(&checksums(
            (0..SYSTEMS.len()).filter(|other| *other != missing),
        ));

        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let problem = String::from_utf8(output.stderr).unwrap();
        assert!(problem.contains(system), "{problem}");
    }
}
