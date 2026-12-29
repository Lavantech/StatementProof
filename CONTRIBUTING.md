# Engineering conventions

Development is private until licensing and contribution terms have been resolved. Do not submit external contributions or publish builds yet.

## Changes

- Work in small changes tied to a roadmap stage. Describe the observable behavior and its failure modes.
- Use Rust 2024 and inherit package metadata and lints from the Cargo workspace. Include Cargo.lock in changes to dependencies. Clippy runs on `src/` only, so tests may use `unwrap()`. To allow a denied lint, use `#[expect(clippy::lint_name, reason = "...")]` on the smallest item that needs it.
- Keep business rules deterministic and free of I/O. Put external SDKs, formats and storage behind application-owned interfaces. Add modules when an actual use case requires them.
- Build for statements from any bank. Never name a financial institution in code, tests, docs or commit messages.
- Before writing general-purpose code, look for a maintained library and test it against the project's rules. Consider its upkeep, license and extra dependencies. When none fits, say why in the pull request.
- Name source files after what they contain and keep each `lib.rs` as a short index of modules and public exports.
- Comments are banned, doc comments included. Say it with a name, a type or a test, or put it in `docs/`. When code is unsafe to change without a comment, write `// !!! COMMENT EXCEPTION: <reason>` on its own line, with `#`, `--` or `/*` where the language needs it. Every check run prints it. Use typed outcomes for uncertainty and typed errors for failures. Keep sensitive input out of diagnostics. Unsafe code is forbidden.
- Record changes to architecture or public contracts in the decision register. Version format readers when introduced. A database migration never changes once it is on `main`. Add the next numbered file in `crates/workspace-store/src/migrations/` instead.
- Develop on macOS or Linux. Keep shared scripts portable across both platforms and run `sh scripts/check.sh` before review. Treat a failed check as a failed build.

## Tests

In each crate, keep code in `src/` and tests in `tests/`. Name each test file after the module it covers, such as `tests/source_selection_tests.rs` for `src/source_selection.rs`. These tests use the crate's public API, so do not put test modules in `src/`. When several test files share helpers, put them in one test program, such as `tests/review_server_tests/main.rs`, with one module for each file. Test behavior across crates via explicit test targets in the root `tests/Cargo.toml`, also named after the behavior they cover. Use synthetic sources in memory, or in a temporary folder when the test is about files. Keep real statements out of fixtures, expected outputs, snapshots, CI, issues and logs.

For each new reader add independently calculated expected rows, an unknown layout, missing data, repeated purchases, sign and date differences and conflicting evidence. Test failures as strictly as successes. Provider tests use fakes without network access. Exercise retries, privacy boundaries, malformed input, reconciliation and independent OFX parsing as the pipeline grows.

A passing test can still miss a mistake. `sh scripts/check_tests_notice_broken_code.sh <base branch>` breaks each changed function in small ways and runs that crate's own tests. A break that no test notices is printed as `MISSED`. Add a test that fails for it, or delete the code if it does nothing. Install the tool once with `cargo install --locked cargo-mutants@27.1.0`. CI runs the script on every pull request, against the branch it targets, in four parts at the same time. `PART=0/4` runs the first of them.

The Docker setup has its own tests, which `scripts/check.sh` only compiles. They need Docker and a fresh image. CI runs them on every pull request and prints the measured performance.

```sh
docker compose build
cargo test --package syncengine-program --test container_tests -- --ignored --nocapture
```

The future opt-in local acceptance suite must read fixtures from outside this checkout. It must never run in shared CI. Review the staged diff manually for financial information and secrets before any commit.
