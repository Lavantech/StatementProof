# Contributing to StatementProof

Bug reports, ideas and pull requests are welcome. There is no release yet, and [Releasing](docs/release/README.md) lists what is missing.

**Use made-up data only.** Never put anything from a real statement into an issue, a pull request, a test or a log, not even with changed names or amounts. This repository is public.

## Report a problem or suggest something

Open an [issue](https://github.com/Lavantech/StatementProof/issues/new/choose). A statement that is read wrong is the most useful report. Describe it with a few made-up lines that look the same. Report a security flaw [in private](SECURITY.md#reporting-a-vulnerability) instead.

For a larger change, open an issue first, so that nobody writes code that does not fit.

## Set up your computer

You need macOS or Linux. On Windows, use WSL 2.

```sh
git clone https://github.com/Lavantech/StatementProof.git
cd StatementProof
```

Then choose one of three ways. All of them use the version of Rust in `rust-toolchain.toml`.

| Way | What to do | What you get |
| --- | --- | --- |
| **Nix** | Install [Nix](https://nixos.org/download/) with [flakes turned on](https://wiki.nixos.org/wiki/Flakes#Setup) and run `nix develop`. With [direnv](https://direnv.net/), run `direnv allow` once and the shell opens by itself. | Rust, a C compiler, rust-analyzer, prek, cargo-deny, cargo-mutants and cargo-about, without a virtual machine. Not for Macs with an Intel processor. |
| **Dev container** | Open the folder in VS Code with the [Dev Containers](https://code.visualstudio.com/docs/devcontainers/containers) extension, or in GitHub Codespaces | Rust, rust-analyzer and prek in Docker |
| **rustup** | Install [rustup](https://rustup.rs/) and the build tools: `xcode-select --install` on macOS, `build-essential` on Ubuntu or Debian. Then run `cargo install --locked prek@0.6.2`. | Rust and prek. The other tools are listed under [Checks](#checks). |

Turn on the [checks before a commit](#before-a-commit-and-a-push), then run every check that CI runs on your system. When it passes, you are ready.

```sh
prek install
sh scripts/check.sh
```

[Architecture](docs/architecture/README.md) shows where everything is.

## Make a change

1. Create a branch from `main` and name it after the issue, such as `29-measure-a-model`.
2. Write the test first and see it fail. Then write the code.
3. Run `cargo test --workspace --locked` while you work. `sh scripts/check.sh` runs by itself before a push. A warning is a failure.
4. Run `sh scripts/check_tests_notice_broken_code.sh main`. It shows which changes to your code no test would notice.
5. Add a line under **Unreleased** in the [changelog](CHANGELOG.md) when a user will notice the change. Say what they can do now, not how it is built.
6. Read your diff, commit with `--signoff` and open a pull request. Keep it small, and describe what a user or a caller sees and what happens when something fails.

The owner reviews and merges. CI has to pass first.

## Contribution terms

- You keep the copyright of what you write, and you offer it under both licenses of the project, [MIT](LICENSE-MIT) and [Apache 2.0](LICENSE-APACHE). There is no other agreement to sign.
- You confirm with `git commit --signoff` that you may do so, as described in the [Developer Certificate of Origin](https://developercertificate.org/). The name and email address in a commit become public.
- Code from elsewhere needs a license from the lists in `deny.toml` and `about.toml`. Say in the pull request where it comes from.

## Rules for the code

- Keep business rules deterministic and free of I/O. Put external SDKs, formats and storage behind application-owned interfaces. Add modules when an actual use case requires them.
- Build for statements from any bank. Never name a financial institution in code, tests, docs or commit messages.
- Before writing general-purpose code, look for a maintained library and test it against the project's rules. Consider its upkeep, license and extra dependencies. When none fits, say why in the pull request, without naming the ones you did not choose.
- Name another project only when StatementProof uses it or a user needs it, never as an origin, a comparison or an alternative.
- Name source files after what they contain, and keep each `lib.rs` as a short index of modules and public exports.
- Comments are banned, doc comments included. Say it with a name, a type or a test, or put it in `docs/`. When code is unsafe to change without a comment, write `// !!! COMMENT EXCEPTION: <reason>` on its own line, with `#`, `--` or `/*` where the language needs it. Every check run prints it.
- Use typed outcomes for uncertainty and typed errors for failures. Keep sensitive input out of diagnostics. Unsafe code is forbidden.
- Use Rust 2024 and inherit package metadata and lints from the Cargo workspace. Clippy runs on `src/` only, so tests may use `unwrap()`. To allow a denied lint, use `#[expect(clippy::lint_name, reason = "...")]` on the smallest item that needs it.
- Include `Cargo.lock` in changes to dependencies. To upgrade Rust, change the version in `rust-toolchain.toml` and run `nix flake update rust-overlay`, which has to know the new version.
- Record changes to architecture or public contracts in the [decision register](docs/decisions/README.md). Version format readers when introduced.
- A database migration never changes once it is on `main`. Add the next numbered file in `crates/workspace-store/src/migrations/` instead.
- Keep shared scripts portable between macOS and Linux.

## Tests

In each crate, keep code in `src/` and tests in `tests/`. Tests use the crate's public API, so do not put test modules in `src/`. Name each test file after the module it covers, such as `verified_statement_tests.rs` for `src/verified_statement.rs`.

A crate has one test program, such as `tests/domain_tests/main.rs`, with one module for each file. Rust links every program with all dependencies, so a program for each file makes the checks slower. Files that need Docker or real statements get a program of their own. The root `tests/` folder is one more program, for behavior across crates. `scripts/check.sh` fails when a Rust file has no `mod` line, because its tests would never run.

Use synthetic sources in memory, or in a temporary folder when the test is about files. Keep real statements out of fixtures, expected outputs, snapshots, CI, issues and logs.

For each change to the PDF reader add independently calculated expected rows, an unknown layout, missing data, repeated purchases, sign and date differences and conflicting evidence. Test failures as strictly as successes. Tests play the assistant themselves and never ask a real model. Exercise retries, privacy boundaries, malformed input, reconciliation and independent OFX parsing as the pipeline grows. `crates/program/tests/program_tests/backup_guide_tests.rs` runs the backup commands of the home server guide as they are written there, and `tests/document_links_contract.rs` finds broken links in these documents.

`tests/made_up_statements/` makes up statements and runs them from the PDF to the export. It checks these rules:

- A right PDF with a right reading of the assistant is exported to the cent, in every format.
- One mistake on the PDF or in the reading of the assistant blocks the statement.
- A direction that the PDF does not prove is never exported without asking.
- Every statement is exported, or it waits for the owner.
- A file that cannot be read never holds back another statement.
- A statement that is downloaded again is never exported twice.

When you find a new way to get a wrong export, add it there as a `Mistake` or a `Slip` before you fix it. The seed is fixed, so every run uses the same statements. To search further, raise the number of cases and change the seed in `tests/support/made_up_statement.rs` without committing it.

## Checks

Each script runs on your computer the same way as in CI.

| Script | What it checks | What it needs |
| --- | --- | --- |
| `check.sh` | Comments, files that are never compiled, format, Clippy and all tests | |
| `check_tests_notice_broken_code.sh <base branch>` | Whether a test fails when a changed function is broken | `cargo install --locked cargo-mutants@27.1.0` |
| `check_private_data.sh` | Whether a file could be a statement, a database or a key, and whether a line holds a number that could be a real card | |
| `check_sign_off.sh <base branch>` | Whether every commit that is not on the base branch is [signed off](#contribution-terms) | |
| `check_dependencies.sh` | Known flaws and unsuitable licenses in the dependencies | `cargo install --locked cargo-deny@0.22.3` |
| `check_for_secrets.sh` | Secrets, and files that could be statements, in the whole history | Docker |
| `check_homebrew_formula.sh <folder with programs>` | Whether Homebrew can install StatementProof. CI runs it when something about installing changes. It refuses to run elsewhere unless you allow it. | Homebrew and Python |
| `check_release.sh` | Whether the version, the changelog and the tag [fit together](docs/release/README.md#publishing-a-release) | |

No check can recognize a real merchant or amount, so read the staged diff yourself before any commit.

### Before a commit and a push

`prek install` lets Git run the checks of `prek.toml` for you. The repository is public, so a statement or a key must never get into a commit.

| When | What stops it |
| --- | --- |
| Before a commit, in a few seconds | A statement, database, key or card number, a secret, a file above 500 KB, a comment, a Rust file that is never compiled or not formatted, a conflict marker, a broken TOML, YAML or JSON file, or a commit on `main` |
| After you wrote the commit message | A commit without a [sign-off](#contribution-terms) |
| Before a push, in some minutes | Everything in `check.sh` |

`prek run` checks what you staged, and `prek run --all-files` checks every file. The first commit takes longer, because prek builds gitleaks. CI runs the same checks, so skipping them with `--no-verify` only moves the failure there. A secret that was pushed is public at once, so never skip them for a file you did not read.

### Good to know

**Broken code.** A passing test can still miss a mistake. The script breaks each changed function in small ways and runs that crate's own tests. It works on copies of the checkout, and `JOBS=4` uses four at the same time. A break that no test notices is printed as `MISSED`. Add a test that fails for it, or delete the code if it does nothing. The script refuses to run while Git does not know a new Rust file, because it would skip that file. CI runs it on every pull request, against the branch it targets, in four parts at the same time. `PART=0/4` runs the first of them.

**Ready-made programs.** The first script builds the program for your computer the way a release does, with the license texts of its libraries. It needs `cargo install --locked --features cli cargo-about@0.9.0` and [jq](https://jqlang.org/). The test then installs that program into a temporary home folder, connects it and exports a statement.

```sh
sh scripts/build_program.sh
STATEMENTPROOF_RELEASE="file://$PWD/target/programs" cargo test \
    --package statementproof-program --test program_tests ready_made_program_tests -- --ignored
```

**Docker.** The Docker setup has its own tests, which `check.sh` only compiles. CI runs them on every pull request and prints the measured performance.

```sh
docker compose build
cargo test --package statementproof-program --test container_tests -- --ignored --nocapture
```

**Real statements.** The [acceptance run](docs/release/README.md#acceptance-run-with-real-statements) reads them from a folder outside this checkout. It is opt-in and refuses to run in CI.

**CI.** Pull requests restore the compiled dependencies and the layers of the Docker image that the last run on `main` saved. A change to `Cargo.lock` or to the Rust version builds them again. Actions are pinned to a commit, with the version in the name of the step. The Nix shell and the dev container run all checks too, but only when one of their files changes. GitHub sometimes has no macOS machine for a job and cancels it after 15 minutes. The workflow `retry.yml` then starts that job again, three times at most. It never repeats a check that failed.
