# StatementProof

A self-hosted statement processor for people who want to import verified transactions into their financial software.

**Current stage: Release, not yet approved.** An AI assistant can ask the program `statementproof` to process statements, follow the progress and export the results, and it sees only counts, dates, states and reason codes. The program opens statement files from the folders the owner authorizes for each workspace, sets exact copies aside, and pairs each CSV with its PDF by the transactions both contain. It reads CSV statements from any bank and turns them into transactions. When it does not know the column names, the owner matches them, with suggestions from AI if it is on. It reads balances, the statement period and the masked account number from the paired PDF without AI, then lists every point where the CSV and the PDF disagree and every row the PDF does not cover. When a CSV and its PDF agree, it records the statement in the workspace's own SQLite database. It keeps corrections as new revisions, continues after an interruption, and exports only what is new or corrected. Each export is an OFX, CSV or XLSX file that is read back and checked before it is published in the workspace's outbox. When something is missing, it asks the owner in a form that opens in the conversation with the assistant. The answer goes to the program and not to the assistant's model, and it is checked before it counts. A PDF without a CSV is read by an AI model that the owner chose, on their own computer or in the cloud. The model only proposes, and the program checks every proposal against the page and the balances. On a home server, the program runs in Docker, and an assistant on another device needs a key. Use synthetic inputs only.

[MCP server](docs/mcp/README.md) explains how to set it up and what the assistant can see. [Answering questions](docs/questions/README.md) explains what StatementProof asks and when. [Using AI](docs/ai/README.md) explains how to choose a model and what it sees. [Home server](docs/homelab/README.md) explains how to run it in Docker, reach it from other devices, back it up and recover it.

## Install

With [Homebrew](https://brew.sh/), on macOS or Linux:

```sh
brew tap lavantech/statementproof https://github.com/Lavantech/StatementProof
brew install --HEAD lavantech/statementproof/statementproof
statementproof setup
```

`setup` creates the folders and the configuration file, connects Claude Code if it is installed, and prints the settings for other assistants. The [MCP server guide](docs/mcp/README.md#set-it-up) explains every step and shows how to install without Homebrew.

## Develop on macOS or Linux

Use a POSIX shell and the pinned Rust version. The external Rust libraries so far are [jiff](https://crates.io/crates/jiff) for dates, [csv](https://crates.io/crates/csv) for CSV fields, [rust_decimal](https://crates.io/crates/rust_decimal) for exact decimal amounts, [pdf_oxide](https://crates.io/crates/pdf_oxide) for the text of a PDF, [cap-std](https://crates.io/crates/cap-std) to stay inside authorized folders, [cap-tempfile](https://crates.io/crates/cap-tempfile) to publish a file in one step, [sha2](https://crates.io/crates/sha2) for file fingerprints and the hash of that key, [quick-xml](https://crates.io/crates/quick-xml) to write OFX text safely, [roxmltree](https://crates.io/crates/roxmltree) to read it back, [rust_xlsxwriter](https://crates.io/crates/rust_xlsxwriter) to write XLSX, [calamine](https://crates.io/crates/calamine) to read it back, [rusqlite](https://crates.io/crates/rusqlite) with its bundled SQLite for storage, [rusqlite_migration](https://crates.io/crates/rusqlite_migration) for database versions, [strum](https://crates.io/crates/strum) for the names of review causes, [rmcp](https://crates.io/crates/rmcp) for the Model Context Protocol, [tokio](https://crates.io/crates/tokio) to run it, [serde](https://crates.io/crates/serde), [serde_json](https://crates.io/crates/serde_json) and [schemars](https://crates.io/crates/schemars) for its answers and their schemas, [toml](https://crates.io/crates/toml) for the configuration file, [clap](https://crates.io/crates/clap) for the command line, [etcetera](https://crates.io/crates/etcetera) for the usual folders of the system, [which](https://crates.io/crates/which) to find installed programs, [axum](https://crates.io/crates/axum) to answer assistants on other devices, [getrandom](https://crates.io/crates/getrandom) for the key of an assistant, [http](https://crates.io/crates/http) to read a web address and [base16ct](https://crates.io/crates/base16ct) to write fingerprints as text. [pdf-writer](https://crates.io/crates/pdf-writer) draws made-up statements for the measurement of a model and for the tests. The tests build their folders with [tempfile](https://crates.io/crates/tempfile), and read an OFX file with [ofx-kit](https://crates.io/crates/ofx-kit), a reader by someone else.

1. Install the native build tools. On macOS run `xcode-select --install`. On Ubuntu or Debian install `build-essential`.
2. Install [rustup](https://rustup.rs/). `rust-toolchain.toml` pins the Rust version, rustfmt and Clippy for local development and CI. To upgrade Rust, change the version there.
3. From the repository root, run the same checks as the macOS and Linux CI jobs.

```sh
sh scripts/check.sh
```

The script rejects comments and Rust files that are never compiled, checks formatting, runs Clippy, and runs every test. Any compiler, Clippy or Cargo warning fails the check, including a crate that does not inherit the workspace lints. Use `cargo test --workspace --locked` for a shorter feedback loop. [Contributing](CONTRIBUTING.md#tests) explains three more scripts. They check whether the tests notice broken code, whether a dependency has a known flaw or an unsuitable license, and whether the history holds a secret.

## Find your way around

| Path | Responsibility |
| --- | --- |
| [Domain](crates/domain/src/lib.rs) | Money, currencies, dates, transactions, statement periods, masked accounts, file fingerprints, source formats, routing outcomes and review reasons |
| [Application](crates/application/src/lib.rs) | Contracts for file access, format detection, statement parsing and PDF evidence. File intake, matching, source selection, reconciliation, verified statements, their history, owner decisions, jobs and exports |
| [CSV statements](crates/csv-statements/src/lib.rs) | Detecting and reading CSV statements from any bank |
| [PDF statements](crates/pdf-statements/src/lib.rs) | Reading evidence from the PDF statement of any bank |
| [Statement files](crates/statement-files/src/lib.rs) | Listing and reading files in the authorized folders of each workspace, and publishing files in its outbox |
| [OFX export](crates/ofx-export/src/lib.rs) | Writing a verified statement as OFX and reading it back |
| [CSV and XLSX export](crates/csv-xlsx-export/src/lib.rs) | Writing the transactions of a verified statement as a table and reading them back |
| [Workspace store](crates/workspace-store/src/lib.rs) | Statements, revisions, jobs, export history and owner decisions of one workspace in SQLite |
| [Local processor](crates/local-processor/src/lib.rs) | The configuration file, and all of the above put together for each workspace |
| [MCP server](crates/mcp-server/src/lib.rs) | The tools an assistant can call, what they answer, the forms with questions for the owner, and the key for calls over HTTP |
| [Model measurement](crates/model-measurement/src/lib.rs) | Made-up statements with known answers, and how well an AI model reads them |
| [PDF drawing](crates/pdf-drawing/src/lib.rs) | Drawing a made-up statement as PDF, for the measurement and the tests |
| [Program](crates/program/src/main.rs) | The command `statementproof` |
| [Statement text](crates/statement-text/src/lib.rs) | Amounts and dates as statements write them, shared by both readers |
| [Tests across crates](tests/main.rs) | From files in a folder to an OFX file in the outbox, a crash in the middle of a job, and made-up statements with one mistake each |
| [Program tests](crates/program/tests/program_tests/main.rs) | The built program driven by an MCP client, directly and over HTTP |
| [Container tests](crates/program/tests/container_tests/main.rs) | The Docker setup, a backup and its recovery, and the performance targets |
| [Acceptance tests](crates/program/tests/acceptance_tests/main.rs) | The run with real statements outside the repository |
| [Home server guide](docs/homelab/README.md) | Docker, remote access, backup, recovery and measurements |
| [Release guide](docs/release/README.md) | Conditions, procedure, security review and the run with real statements |
| [MCP server guide](docs/mcp/README.md) | Setup, tools, every field and every error |
| [Questions guide](docs/questions/README.md) | What is asked, what an answer can do, and assistants without forms |
| [Architecture](docs/architecture/README.md) | Component boundaries, processing flow and roadmap |
| [Domain and contracts](docs/domain/README.md) | Vocabulary, verification rules and evolution of interfaces |
| [Decision register](docs/decisions/README.md) | Approved architecture decisions and tradeoffs |
| [Contributing](CONTRIBUTING.md) | Development and test conventions |
| [Security](SECURITY.md) | Data handling and reporting |

StatementProof is available under the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your choice. Publishing crates is disabled. Keep bank documents, credentials and generated financial data outside this repository.
