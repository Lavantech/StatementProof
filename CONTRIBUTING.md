# Engineering conventions

Contributions are welcome under the terms below. There is no release yet, and [Releasing](docs/release/README.md) lists what is missing.

## Contribution terms

- You keep the copyright of what you write, and you offer it under both licenses of the project, [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE). There is no other agreement to sign.
- You confirm with `git commit --signoff` that you may do so, as described in the [Developer Certificate of Origin](https://developercertificate.org/). The name and email address in a commit become public.
- Code from elsewhere needs a license from the list in `deny.toml`. Say in the pull request where it comes from.
- Never contribute anything taken from a real statement, not even with changed names or amounts.
- Report a security flaw [in private](SECURITY.md#reporting-a-vulnerability), not in an issue or a pull request.

## Changes

- Work in small changes tied to a roadmap stage. Describe the observable behavior and its failure modes.
- Use Rust 2024 and inherit package metadata and lints from the Cargo workspace. Include Cargo.lock in changes to dependencies. Clippy runs on `src/` only, so tests may use `unwrap()`. To allow a denied lint, use `#[expect(clippy::lint_name, reason = "...")]` on the smallest item that needs it.
- Keep business rules deterministic and free of I/O. Put external SDKs, formats and storage behind application-owned interfaces. Add modules when an actual use case requires them.
- Build for statements from any bank. Never name a financial institution in code, tests, docs or commit messages.
- Before writing general-purpose code, look for a maintained library and test it against the project's rules. Consider its upkeep, license and extra dependencies. When none fits, say why in the pull request.
- Name source files after what they contain and keep each `lib.rs` as a short index of modules and public exports.
- Comments are banned, doc comments included. Say it with a name, a type or a test, or put it in `docs/`. When code is unsafe to change without a comment, write `// !!! COMMENT EXCEPTION: <reason>` on its own line, with `#`, `--` or `/*` where the language needs it. Every check run prints it. Use typed outcomes for uncertainty and typed errors for failures. Keep sensitive input out of diagnostics. Unsafe code is forbidden.
- Add a line under **Unreleased** in the [changelog](CHANGELOG.md) when a user will notice the change. Say what they can do now, not how it is built.
- Record changes to architecture or public contracts in the decision register. Version format readers when introduced. A database migration never changes once it is on `main`. Add the next numbered file in `crates/workspace-store/src/migrations/` instead.
- Develop on macOS or Linux. Keep shared scripts portable across both platforms and run `sh scripts/check.sh` before review. Treat a failed check as a failed build.

## Tests

In each crate, keep code in `src/` and tests in `tests/`. Tests use the crate's public API, so do not put test modules in `src/`. Name each test file after the module it covers, such as `source_selection_tests.rs` for `src/source_selection.rs`.

A crate has one test program, such as `tests/domain_tests/main.rs`, with one module for each file. Rust links every program with all dependencies, so a program for each file makes the checks slower. Files that need Docker or real statements get a program of their own. The root `tests/` folder is one more program, for behavior across crates. `scripts/check.sh` fails when a Rust file has no `mod` line, because its tests would never run.

Use synthetic sources in memory, or in a temporary folder when the test is about files. Keep real statements out of fixtures, expected outputs, snapshots, CI, issues and logs.

For each new reader add independently calculated expected rows, an unknown layout, missing data, repeated purchases, sign and date differences and conflicting evidence. Test failures as strictly as successes. Provider tests use fakes without network access. Exercise retries, privacy boundaries, malformed input, reconciliation and independent OFX parsing as the pipeline grows.

`tests/made_up_statements/` makes up statements and runs them from the files to the export. It checks five rules that were broken before:

- A CSV that agrees with its PDF is exported to the cent.
- One mistake in the CSV, on the PDF or in the answer of a model blocks the statement.
- Every CSV row is exported, or it is listed as left out.
- A file that cannot be read never holds back another statement.
- New bank IDs never lose, repeat or swap a transaction that was exported.

When you find a new way to get a wrong export, add it there as a `Mistake` or a `Slip` before you fix it. The seed is fixed, so every run uses the same statements. To search further, raise the number of cases and change the seed in `tests/support/made_up_statement.rs` without committing it.

A passing test can still miss a mistake. `sh scripts/check_tests_notice_broken_code.sh <base branch>` breaks each changed function in small ways and runs that crate's own tests. It works on copies of the checkout, and `JOBS=4` uses four at the same time. A break that no test notices is printed as `MISSED`. Add a test that fails for it, or delete the code if it does nothing. The script refuses to run while Git does not know a new Rust file, because it would skip that file. Install the tool once with `cargo install --locked cargo-mutants@27.1.0`. CI runs the script on every pull request, against the branch it targets, in four parts at the same time. `PART=0/4` runs the first of them.

The Docker setup has its own tests, which `scripts/check.sh` only compiles. They need Docker and a fresh image. CI runs them on every pull request and prints the measured performance.

```sh
docker compose build
cargo test --package statementproof-program --test container_tests -- --ignored --nocapture
```

The [acceptance run](docs/release/README.md#acceptance-run-with-real-statements) reads real statements from a folder outside this checkout. It is opt-in and refuses to run in CI.

Three more checks run in CI. `sh scripts/check_dependencies.sh` looks for known flaws and unsuitable licenses in the dependencies. Install its tool once with `cargo install --locked cargo-deny@0.22.3`. `sh scripts/check_for_secrets.sh` searches the whole history for secrets and for files that could be statements. It needs Docker. `sh scripts/check_homebrew_formula.sh` installs StatementProof with Homebrew when the formula or the Rust version changes, and refuses to run elsewhere unless you allow it. `crates/program/tests/program_tests/backup_guide_tests.rs` runs the backup commands of the home server guide as they are written there.

Pull requests restore the compiled dependencies and the layers of the Docker image that the last run on `main` saved. A change to `Cargo.lock` or to the Rust version builds them again. Actions are pinned to a commit, with the version in the name of the step.

No check can recognize a real merchant or amount, so read the staged diff yourself before any commit.
