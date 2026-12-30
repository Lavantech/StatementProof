# Architecture

StatementProof is a Rust Cargo workspace that turns local credit card statements from any bank into verified files. Getting statements from the website of a bank will be another project with its own repository. It only has to put files into a folder that StatementProof reads, and StatementProof works without it.

## From a file to an export

1. **Take in files.** List the PDFs in the authorized folders of a workspace, fingerprint each one and set exact copies aside.
2. **Read the PDF twice.** Code reads the period, the balances, the account and the transactions it recognizes. Then the AI model that the owner chose reads all transactions, page by page.
3. **Verify.** Find every text of the model on the page, compare its transactions with the ones that code found, and compare the balances with the sum. The arithmetic is exact. A correct total alone is not enough.
4. **Compare with the history.** A clear correction becomes a new revision. An unclear one waits for the owner, and other statements go on.
5. **Export.** Write what is new or corrected, read the file back with other code, compare it, publish it in one step and remember what it held.

The [contract](../domain/README.md) defines each step exactly.

## Boundaries

A modular monolith. Dependencies point inward, and the domain knows nothing about files, databases, formats or AI. The application coordinates the work and owns narrow interfaces, and the other crates implement them. `statementproof-local-processor` puts everything together and takes the policy from the configuration file.

```mermaid
flowchart TD
  MCP[MCP server] --> App[Application use cases]
  Forms[Forms for the owner] --> MCP
  App --> Domain[Domain rules and evidence]
  Reader[PDF reader] --> Ports[Application ports]
  Providers[AI models] --> Reading[Page reading and hidden words]
  Reading --> Ports
  Storage[SQLite and local files] --> Ports
  Writer[Export writers and validators] --> Ports
  App --> Ports
  Ports --> Domain
```

- The PDF reader and the export writers work on bytes. Only `statementproof-statement-files` opens and writes statement files, and only `statementproof-workspace-store` opens the database.
- `statementproof-language-models` is the only crate that connects to another service.
- Nothing can authorize a financial action.

## Crates

Every crate is in `crates/` and is named `statementproof-` and its folder.

| Crate | Responsibility | Built on |
| --- | --- | --- |
| [domain](../../crates/domain/src/lib.rs) | Money, currencies, dates, transactions, statement periods, masked accounts and fingerprints | |
| [application](../../crates/application/src/lib.rs) | The interfaces for everything outside. File intake, AI proposals, reconciliation, verified statements, their history, owner decisions, jobs and exports | domain |
| [statement-text](../../crates/statement-text/src/lib.rs) | Amounts and dates as statements write them, shared by the PDF reader and the forms | application |
| [pdf-statements](../../crates/pdf-statements/src/lib.rs) | Reading evidence from the PDF statement of any bank, and the dates and amounts that a model points to | statement-text |
| [ai-reading](../../crates/ai-reading/src/lib.rs) | Asking a model about a page, hiding words, and checking the form of the answer | application |
| [language-models](../../crates/language-models/src/lib.rs) | The connections to Ollama, OpenAI and Anthropic | ai-reading |
| [statement-files](../../crates/statement-files/src/lib.rs) | Listing and reading files in the authorized folders, and publishing files in the outbox | application |
| [ofx-export](../../crates/ofx-export/src/lib.rs) | Writing a verified statement as OFX and reading it back | application |
| [csv-xlsx-export](../../crates/csv-xlsx-export/src/lib.rs) | Writing the transactions of a verified statement as a table and reading them back | application |
| [workspace-store](../../crates/workspace-store/src/lib.rs) | Statements, revisions, jobs, export history and owner decisions of one workspace in SQLite | application |
| [local-processor](../../crates/local-processor/src/lib.rs) | The configuration file, and all of the above put together for each workspace | all above |
| [mcp-server](../../crates/mcp-server/src/lib.rs) | The tools for an assistant and their answers, the forms for the owner, and the key for calls over HTTP | local-processor, statement-text |
| [pdf-drawing](../../crates/pdf-drawing/src/lib.rs) | Drawing a made-up statement as PDF, for the measurement and the tests | |
| [model-measurement](../../crates/model-measurement/src/lib.rs) | Made-up statements with known answers, and how well an AI model reads them | pdf-statements, workspace-store, pdf-drawing |
| [program](../../crates/program/src/main.rs) | The command `statementproof` | mcp-server, model-measurement |

Each crate has its own tests in `tests/`. These cover more than one crate.

| Tests | What they cover |
| --- | --- |
| [Across crates](../../tests/main.rs) | From files in a folder to a file in the outbox, a crash in the middle of a job, made-up statements with one mistake each, and the links in these documents |
| [Program](../../crates/program/tests/program_tests/main.rs) | The built program driven by an MCP client, directly and over HTTP |
| [Container](../../crates/program/tests/container_tests/main.rs) | The Docker setup, a backup and its recovery, and the performance targets |
| [Acceptance](../../crates/program/tests/acceptance_tests/main.rs) | A run with real statements outside the repository |

## Libraries

| For | Library |
| --- | --- |
| Dates and exact amounts | [jiff](https://crates.io/crates/jiff), [rust_decimal](https://crates.io/crates/rust_decimal) |
| Reading PDF | [pdf_oxide](https://crates.io/crates/pdf_oxide) |
| Staying inside authorized folders and publishing a file in one step | [cap-std](https://crates.io/crates/cap-std), [cap-tempfile](https://crates.io/crates/cap-tempfile) |
| Writing OFX and reading it back | [quick-xml](https://crates.io/crates/quick-xml), [roxmltree](https://crates.io/crates/roxmltree) |
| Writing CSV and reading it back | [csv](https://crates.io/crates/csv) |
| Writing XLSX and reading it back | [rust_xlsxwriter](https://crates.io/crates/rust_xlsxwriter), [calamine](https://crates.io/crates/calamine) |
| Storage and database versions | [rusqlite](https://crates.io/crates/rusqlite) with its bundled SQLite, [rusqlite_migration](https://crates.io/crates/rusqlite_migration) |
| The Model Context Protocol and its answers | [rmcp](https://crates.io/crates/rmcp), [tokio](https://crates.io/crates/tokio), [serde](https://crates.io/crates/serde), [serde_json](https://crates.io/crates/serde_json), [schemars](https://crates.io/crates/schemars) |
| Assistants on other devices | [axum](https://crates.io/crates/axum), [http](https://crates.io/crates/http), [getrandom](https://crates.io/crates/getrandom) for the key |
| AI models | [ureq](https://crates.io/crates/ureq) |
| Fingerprints and hashes | [sha2](https://crates.io/crates/sha2), [base16ct](https://crates.io/crates/base16ct) |
| Command line, configuration and setup | [clap](https://crates.io/crates/clap), [toml](https://crates.io/crates/toml), [etcetera](https://crates.io/crates/etcetera) for the usual folders, [which](https://crates.io/crates/which) to find programs, [shlex](https://crates.io/crates/shlex) for names in a command |
| Characters that nobody can see | [icu_properties](https://crates.io/crates/icu_properties) |
| Names of review causes and settings | [strum](https://crates.io/crates/strum) |
| Drawing made-up statements | [pdf-writer](https://crates.io/crates/pdf-writer) |
| Tests only | [proptest](https://crates.io/crates/proptest), [tempfile](https://crates.io/crates/tempfile), [ofx-kit](https://crates.io/crates/ofx-kit) as an OFX reader by someone else, [comrak](https://crates.io/crates/comrak) for the links in these documents |

## Storage and trust

One owner can keep separate personal and business workspaces. Each has its own database file in its own state folder. The owner chooses how long details are kept.

| Retention | What is kept | What is lost |
| --- | --- | --- |
| Persistent, the default | Every revision, job and export | Nothing. A restart loses at most the statement that was being processed, and that one is processed again. |
| Hybrid | Everything until each current transaction of a statement was exported and the chosen number of days has passed. After that only the account digits, currency, period and balances of the statement, its export history and its jobs | The transactions of an old statement. Processing it again goes to review as `details_forgotten`, because a correction can no longer be compared. A full export leaves it out and says so. |
| Stateless | Nothing on disk | Jobs, corrections, decisions and export history end with the process. After a restart every statement counts as new, so an incremental export repeats everything. |

Old details are forgotten when the store is opened and when a job starts. The days count from the first export of each transaction, so exporting everything again postpones nothing. Switching from Persistent to Hybrid forgets right away what is already old enough, and that cannot be undone. Switching back keeps new details from then on.

A job lists its statements when it starts and processes them in that order. Each result is saved in the same database transaction as the mark that the statement is finished, so an interruption leaves both or neither. The job continues at its first unfinished statement and skips none. A statement whose PDF changed in the meantime goes to review as `pdf_changed`, and the next job picks up the new one. When an AI model cannot be reached, its PDFs wait and the other statements continue. The next job starts at the first page that was not read. StatementProof never switches to another model by itself.

A job runs on a background thread, and the assistant asks for its status. When the assistant disconnects, the program stops and the job is interrupted. The next `process_statements` continues it. In a stateless workspace the job is lost, and its statements are processed again.

The [MCP server](../mcp/README.md) returns opaque job references, progress and minimized summaries. It asks the owner in [forms](../questions/README.md) that the assistant shows. It binds an answer to the workspace, the exact PDF and the revision, and checks it with the same rules before it is saved. The assistant's model cannot approve an extraction. On a [home server](../homelab/README.md), one process serves every assistant over HTTP and shares each database, and a job continues when an assistant disconnects. See [security requirements](../../SECURITY.md).

## Roadmap

Stages are listed in the order they were built. All of them are done except the last one, which [waits for the owner](../release/README.md).

| Stage | Completion evidence |
| --- | --- |
| Foundation | Cargo workspace, build, format, tests and CI configuration |
| Financial model | Exact money, currency, signed direction, dates and tested invariants |
| PDF evidence | Balances, period, masked account and recognizable transactions read from a PDF without AI, with contradictions named and never settled |
| File intake | Workspaces, authorized folders and exact duplicate filtering |
| OFX | Validated credit card exports that keep the bank's own transaction IDs and never invent one, tested against independent readers and a manual import of synthetic data into a budget program |
| Persistence | SQLite migrations, revisions, duplicate handling, incremental exports, checkpoints and recovery tests |
| MCP | Bulk jobs, progress, counts for each statement, review status and exports through a local server |
| Review | The owner answers open questions through the assistant, and each answer is checked before it counts |
| AI | Transactions of a PDF read by a local or a cloud model, with privacy and outage tests |
| Homelab | Docker, authenticated remote access, deployment documentation, recovery and performance measurements |
| PDF only | Input is limited to PDF statements, a decision with its [reasons](../decisions/README.md). An earlier version also read CSV files. |
| Release | License, contribution terms, security review and acceptance gates approved |

Some limits remain.

- Every statement needs an [AI model](../ai/README.md) that the owner chose. Without one, nothing can be exported.
- An export needs the account, the period, both balances and the currency. What the PDF does not show, the owner copies from it into a form.
- A transaction that does not agree with the PDF stays blocked. The owner can only let AI read the PDF again.

Performance targets on two cores and 2 GB RAM are under 100 MB idle memory, under 1% idle CPU, startup under five seconds, and 120 statements with 24,000 transactions in under a minute with peak memory below 512 MB, not counting the time of the AI model. The [home server guide](../homelab/README.md#what-it-needs) lists the measured values, and a test in CI fails when one of them is missed. Installation on a clean host has a ten-minute target.
