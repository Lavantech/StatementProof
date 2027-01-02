# Architecture

StatementProof is a Rust Cargo workspace that turns local credit card statements from any bank into verified files. Getting statements from the website of a bank will be another project with its own repository. It only has to put files into a folder that StatementProof reads, and StatementProof works without it.

## From a file to an export

1. **Take in files.** List the PDFs in the named folder, or in all permitted folders, fingerprint each one and set exact copies aside.
2. **Read the PDF twice.** Code reads the period, the balances, the account and the transactions it recognizes. Then the owner's assistant reads all transactions, page by page, with names and amounts hidden.
3. **Verify.** Find every text of the assistant on the page, compare its transactions with the ones that code found, and compare the balances with the sum. The arithmetic is exact. A correct total alone is not enough.
4. **Compare with the history.** A clear correction becomes a new revision. An unclear one waits for the owner, and other statements go on.
5. **Export.** Write what is new or corrected, or whose file is gone, read the file back with other code, compare it, publish it in one step and remember what it held.

The [contract](../domain/README.md) defines each step exactly.

## Boundaries

A modular monolith. Dependencies point inward, and the domain knows nothing about files, databases, formats or AI. The application coordinates the work and owns narrow interfaces, and the other crates implement them. `statementproof-local-workspace` puts everything together and takes the policy from the configuration file.

```mermaid
flowchart TD
  Assistant[The owner's assistant] --> MCP[MCP server]
  MCP --> App[Application use cases]
  MCP --> Hidden[Hidden words]
  Forms[Forms for the owner] --> MCP
  App --> Domain[Domain rules and evidence]
  Reader[PDF reader] --> Ports[Application ports]
  Storage[SQLite and local files] --> Ports
  Writer[Export writers and validators] --> Ports
  App --> Ports
  Ports --> Domain
```

- The PDF reader and the export writers work on bytes. Only `statementproof-statement-files` opens and writes statement files, and only `statementproof-workspace-store` opens the database.
- Nothing connects to another service. The assistant calls StatementProof and never the other way round.
- Nothing can authorize a financial action.

## Crates

Every crate is in `crates/` and is named `statementproof-` and its folder.

| Crate | Responsibility | Built on |
| --- | --- | --- |
| [domain](../../crates/domain/src/lib.rs) | Money, currencies, dates, transactions, statement periods, masked accounts and fingerprints. Amounts and dates as statements write them | |
| [application](../../crates/application/src/lib.rs) | The interfaces for everything outside. File intake, AI proposals, reconciliation, verified statements, their history, owner decisions and exports | domain |
| [pdf-statements](../../crates/pdf-statements/src/lib.rs) | Reading evidence from the PDF statement of any bank, and the dates and amounts that a model points to | application |
| [tesseract](../../crates/tesseract/src/lib.rs) | Turning the picture of a scanned page into text with the program Tesseract | pdf-statements |
| [hidden-pages](../../crates/hidden-pages/src/lib.rs) | Replacing words and amounts of a page with codes, and putting them back | application |
| [statement-files](../../crates/statement-files/src/lib.rs) | Listing and reading files in the permitted folders, publishing files in the outbox, and seeing whether they still exist | application |
| [export-files](../../crates/export-files/src/lib.rs) | Writing a verified statement as OFX, CSV or XLSX, and reading it back with other code | application |
| [workspace-store](../../crates/workspace-store/src/lib.rs) | Statements, revisions, export history and owner decisions in SQLite | application |
| [local-workspace](../../crates/local-workspace/src/lib.rs) | The configuration file, and all of the above put together | all above |
| [mcp-server](../../crates/mcp-server/src/lib.rs) | The tools for an assistant and their answers, the forms for the owner, and the key for calls over HTTP | local-workspace |
| [made-up-statements](../../crates/made-up-statements/src/lib.rs) | Made-up statements with known answers, drawn as PDF, and how well a model reads them | application |
| [program](../../crates/program/src/main.rs) | The command `statementproof` | mcp-server, made-up-statements |

Each crate has its own tests in `tests/`. These cover more than one crate.

| Tests | What they cover |
| --- | --- |
| [Across crates](../../tests/main.rs) | From files in a folder to a file in the outbox, a crash between two statements, made-up statements with one mistake each, and the links in these documents |
| [Program](../../crates/program/tests/program_tests/main.rs) | The built program driven by an MCP client, directly and over HTTP, and the scripts that install and release it |
| [Container](../../crates/program/tests/container_tests/main.rs) | The Docker setup, a backup and its recovery, and the performance targets |
| [Acceptance](../../crates/program/tests/acceptance_tests/main.rs) | A run with real statements outside the repository |

## Libraries

| For | Library |
| --- | --- |
| Dates and exact amounts | [jiff](https://crates.io/crates/jiff), [rust_decimal](https://crates.io/crates/rust_decimal) |
| Reading PDF | [pdf_oxide](https://crates.io/crates/pdf_oxide) |
| Reading and writing several files at the same time | [rayon](https://crates.io/crates/rayon) |
| Staying inside permitted folders and publishing a file in one step | [cap-std](https://crates.io/crates/cap-std), [cap-tempfile](https://crates.io/crates/cap-tempfile) |
| Writing OFX and reading it back | [quick-xml](https://crates.io/crates/quick-xml), [roxmltree](https://crates.io/crates/roxmltree), [iso_currency](https://crates.io/crates/iso_currency) for the currency codes |
| Writing CSV and reading it back | [csv](https://crates.io/crates/csv) |
| Writing XLSX and reading it back | [rust_xlsxwriter](https://crates.io/crates/rust_xlsxwriter), [calamine](https://crates.io/crates/calamine) |
| Storage and database versions | [rusqlite](https://crates.io/crates/rusqlite) with its bundled SQLite, [rusqlite_migration](https://crates.io/crates/rusqlite_migration) |
| The Model Context Protocol and its answers | [rmcp](https://crates.io/crates/rmcp), [tokio](https://crates.io/crates/tokio), [serde](https://crates.io/crates/serde), [serde_json](https://crates.io/crates/serde_json), [schemars](https://crates.io/crates/schemars) |
| Assistants on other devices | [axum](https://crates.io/crates/axum), [http](https://crates.io/crates/http), [getrandom](https://crates.io/crates/getrandom) for the key |
| Fingerprints and hashes | [sha2](https://crates.io/crates/sha2), [base16ct](https://crates.io/crates/base16ct) |
| Command line, configuration and setup | [clap](https://crates.io/crates/clap), [toml](https://crates.io/crates/toml), [etcetera](https://crates.io/crates/etcetera) for the usual folders, [which](https://crates.io/crates/which) to find programs, [shlex](https://crates.io/crates/shlex) for names in a command |
| Settings of assistants, without changing the rest of the file | [jsonc-parser](https://crates.io/crates/jsonc-parser), [toml_edit](https://crates.io/crates/toml_edit) |
| Characters that nobody can see | [icu_properties](https://crates.io/crates/icu_properties) |
| Names of review causes and settings | [strum](https://crates.io/crates/strum) |
| Made-up statements for the measurement | [pdf-writer](https://crates.io/crates/pdf-writer), [tempfile](https://crates.io/crates/tempfile) |
| Tests only | [ureq](https://crates.io/crates/ureq) as an assistant on another device, [proptest](https://crates.io/crates/proptest), [ofx-kit](https://crates.io/crates/ofx-kit) as an OFX reader by someone else, [comrak](https://crates.io/crates/comrak) for the links in these documents |

## Storage and trust

A workspace is what one configuration file names: the folders, the outbox, and a state folder with one database file. Without a configured outbox, the database remembers the folder the owner chose in the conversation. It also remembers the folder of each exported file, to see later whether the file still exists. An owner who wants to keep accounts apart [writes a second file](../settings/README.md#keep-accounts-apart). The owner chooses how long details are kept.

| Retention | What is kept | What is lost |
| --- | --- | --- |
| Persistent, the default | Every revision, reading and export | Nothing. A restart loses at most the statement that was being processed, and that one is processed again. |
| Hybrid | Everything until each current transaction of a statement was exported and the chosen number of days has passed. After that only the account digits, currency, period and balances of the statement and its export history | The transactions of an old statement. Processing it again goes to review as `details_forgotten`, because a correction can no longer be compared. A full export leaves it out and says so. |
| Stateless | Nothing on disk | Corrections, decisions and export history end with the process. After a restart every statement counts as new, so an incremental export repeats everything. |

Old details are forgotten when the store is opened and each time statements are processed. The days count from the first export of each transaction, so exporting everything again postpones nothing. Switching from Persistent to Hybrid forgets right away what is already old enough, and that cannot be undone. Switching back keeps new details from then on.

Each statement is recorded in a database transaction of its own, so an interruption leaves it complete or not at all. The next export recognizes the PDF of a recorded statement by its fingerprint and does not read it again.

Each page that the assistant read is checked and saved at once. When the assistant stops in the middle, the next one starts at the first page that was not read. In a stateless workspace the readings are lost with the program.

The [MCP server](../mcp/README.md) returns pages with hidden words and minimized summaries. It asks the owner in [forms](../questions/README.md) that the assistant shows. It binds an answer to the exact PDF and the revision, and checks it with the same rules before it is saved. The assistant's model cannot approve an extraction. On a [home server](../homelab/README.md), one process serves every assistant over HTTP and shares the database. See [security requirements](../../SECURITY.md).

## Roadmap

Stages are listed in the order they were built. All of them are done except the last one, which [waits for the owner](../release/README.md).

| Stage | Completion evidence |
| --- | --- |
| Foundation | Cargo workspace, build, format, tests and CI configuration |
| Financial model | Exact money, currency, signed direction, transaction kinds, dates and tested invariants |
| PDF evidence | Balances, period, masked account and recognizable transactions read from a PDF without AI, with contradictions named and never settled |
| File intake | Permitted folders and exact duplicate filtering |
| OFX | Validated credit card exports that keep the bank's own transaction IDs and never invent one, tested against independent readers and a manual import of synthetic data into a budget program |
| Persistence | SQLite migrations, revisions, duplicate handling, incremental exports, checkpoints and recovery tests |
| MCP | Exports of many statements at once, with the reason for each one that waits, through a local server |
| Review | The owner answers open questions through the assistant, and each answer is checked before it counts |
| AI | Transactions of a PDF read by AI, with names and amounts hidden, and privacy tests |
| Homelab | Docker, authenticated remote access, deployment documentation, recovery and performance measurements |
| PDF only | Input is limited to PDF statements, a decision with its [reasons](../decisions/README.md). An earlier version also read CSV files. |
| Assistant reads | The owner's assistant reads the pages through a tool, so StatementProof needs no model and no API key, a decision with its [reasons](../decisions/README.md) |
| Scanned statements | Text of a scan recognized on the owner's computer, and confirmed by the owner before it counts |
| Release | License, contribution terms, security review and acceptance gates approved |

Some limits remain.

- Every statement is read by an [assistant](../ai/README.md). Without one, nothing can be exported.
- An export needs the account, the period, both balances and the currency. What the PDF does not show, the owner copies from it into a form.
- A transaction that does not agree with the PDF stays blocked. The owner can only let AI read the PDF again.

Performance targets on two cores and 2 GB RAM are under 100 MB idle memory, under 1% idle CPU, startup under five seconds, and 120 statements with 24,000 transactions in under a minute with peak memory below 512 MB, not counting the time of the assistant. The [home server guide](../homelab/README.md#what-it-needs) lists the measured values, and a test in CI fails when one of them is missed. Installation on a clean host has a ten-minute target.
