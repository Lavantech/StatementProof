# Architecture

StatementProof is a Rust Cargo workspace. The first supported workflow will convert local credit card statements from any bank to verified OFX through MCP. Getting statements from the website of a bank will be another project with its own repository. It only has to put files into a folder that StatementProof reads, and StatementProof works without it.

## What runs today

```text
statementproof-program (the command statementproof)
    ├── statementproof-mcp-server (serve_assistant, assistant_router, AssistantKey)
    │     └── depends on local-processor
    └── statementproof-model-measurement (MADE_UP_STATEMENTS, measure, Score, Verdict)
          └── depends on the two readers, workspace-store and pdf-drawing

statementproof-local-processor (Configuration, LocalProcessor, LocalWorkspace, ModelReaders)
    └── puts together every crate below

tests/ (contract tests across crates)
    ├── statementproof-csv-statements (CsvStatementReader)
    │     └── depends on statement-text, application and domain
    ├── statementproof-pdf-statements (PdfStatementReader)
    │     └── depends on statement-text, application and domain
    ├── statementproof-statement-files (Workspaces, WorkspaceFolders, OutboxFolder)
    │     └── depends on application and domain
    ├── statementproof-ofx-export (OfxWriter, OfxReader)
    │     └── depends on application and domain
    ├── statementproof-csv-xlsx-export (CsvWriter, CsvReader, XlsxWriter, XlsxReader)
    │     └── depends on application and domain
    ├── statementproof-workspace-store (WorkspaceStore, Retention)
    │     └── depends on application and domain
    ├── statementproof-language-models (OllamaModel, OpenAiModel, AnthropicModel, ApiKey)
    │     └── depends on ai-reading and application
    ├── statementproof-ai-reading (LanguageModel, Question, PageReader, ColumnNameReader, Disclosure)
    │     └── depends on application and domain
    ├── statementproof-statement-text (parse_cents, parse_date, establish_date_order)
    │     └── depends on application and domain
    ├── statementproof-application (StatementSource, FormatDetector, StatementParser,
    │   EvidenceReader, ExportWriter, ExportReader, Outbox, StatementHistory,
    │   JobStore, DecisionStore, TransactionProposer, ProposalReader,
    │   ProposalStore, ColumnMatcher, ColumnMatchStore, take_in_statements, match_statements, plan_extraction, reconcile,
    │   VerifiedStatement, compare_with_history, assess_group, start_job, run_job,
    │   review_statements, discard_wrong_reading, decide, take_back_csv_answers,
    │   export_statements)
    │     └── depends on domain
    └── statementproof-domain (SourceFormat, ExtractionPlan, ReviewReason, Money,
        Currency, Date, EntryDates, Transaction, StatementPeriod, MaskedAccount,
        AmountOwed, Fingerprint)
```

Production behavior today is an MCP server over standard input and output, or over HTTP on a home server in Docker, forms that ask the owner through the assistant, file intake from authorized folders, the matching of each CSV to its PDF, deterministic source selection, the financial types, a reader for CSV statements from any bank, a reader for evidence in their paired PDFs, the comparison of the two, a history of verified statements, jobs that continue after an interruption, checked decisions of the owner, unknown CSV columns matched by the owner, PDFs read by an AI model the owner chose, and the export of recorded statements as OFX, CSV or XLSX. `statementproof-language-models` is the only crate that opens a connection to another service. The readers and the export writers work on bytes. `statementproof-statement-files` opens and writes files, and `statementproof-workspace-store` keeps the database. File intake hands source selection one associated and deduplicated group at a time. It cannot authorize any financial action. See the [contract](../domain/README.md).

## Intended boundaries

Use a modular monolith with application-owned ports. Dependencies point inward. The domain has no dependencies on adapters, I/O, databases or AI. The application coordinates work and owns narrow interfaces. Infrastructure implements those interfaces. `statementproof-local-processor` is the composition root. It constructs the adapters and takes the policy from the configuration file.

```mermaid
flowchart TD
  MCP[MCP server] --> App[Application use cases]
  Forms[Forms for the owner] --> MCP
  App --> Domain[Domain rules and evidence]
  Readers[Bank readers] --> Ports[Application ports]
  Providers[AI models] --> Reading[Page reading and hidden words]
  Reading --> Ports
  Storage[SQLite and local files] --> Ports
  Writer[Export writers and validators] --> Ports
  App --> Ports
  Ports --> Domain
```

Once implemented, each job follows this sequence.

1. Authorize a workspace and discover local inputs. Fingerprint files, filter exact duplicates and associate complementary sources only when identity and evidence agree.
2. Select a primary transaction source. Parse trusted CSV rows first. Send XLSX to review until a reader exists. Use a paired PDF for missing evidence. Optional AI may propose values within the privacy policy.
3. Normalize with exact arithmetic. Reconcile row evidence, period boundaries, amounts, counts and signed balance changes. A balanced total alone is insufficient.
4. Resolve identity across statements. Apply only unambiguous corrections as new revisions. Queue ambiguous cases for the owner and revalidate their resolutions. Unaffected accounts can proceed.
5. Export eligible revisions, independently validate the result, then publish atomically. Record successful export membership for future incremental requests.

## Storage and trust

One owner can keep separate personal and business workspaces. Each has its own database file in its own state folder. The owner chooses how long details are kept.

| Retention | What is kept | What is lost |
| --- | --- | --- |
| Persistent, the default | Every revision, job and export | Nothing. A restart loses at most the statement that was being processed, and that one is processed again. |
| Hybrid | Everything until each current transaction of a statement was exported and the chosen number of days has passed. After that only the account digits, currency, period and balances of the statement, its export history and its jobs | The transactions of an old statement. Processing it again goes to review as `details_forgotten`, because a correction can no longer be compared. A full export leaves it out and says so. |
| Stateless | Nothing on disk | Jobs, corrections, decisions and export history end with the process. After a restart every statement counts as new, so an incremental export repeats everything. |

Old details are forgotten when the store is opened and when a job starts. The days count from the first export of each transaction, so exporting everything again postpones nothing. Switching from Persistent to Hybrid forgets right away what is already old enough, and that cannot be undone. Switching back keeps new details from then on.

A job lists its statements when it starts and processes them in that order. Each result is saved in the same database transaction as the mark that the statement is finished, so an interruption leaves both or neither. The job continues at its first unfinished statement and skips none. A statement whose files changed in the meantime goes to review as `sources_changed`, and the next job picks up the new files. When an AI model cannot be reached, its PDFs wait and the other statements continue. The next job starts at the first page that was not read. StatementProof never switches to another model by itself.

A job runs on a background thread, and the assistant asks for its status. When the assistant disconnects, the program stops and the job is interrupted. The next `process_statements` continues it. In a stateless workspace the job is lost, and its statements are processed again.

The [MCP server](../mcp/README.md) returns opaque job references, progress and minimized summaries. It asks the owner in [forms](../questions/README.md) that the assistant shows. It binds an answer to the workspace, the exact files and the revision, and checks it with the same rules before it is saved. The assistant's model cannot approve an extraction. On a [home server](../homelab/README.md), one process serves every assistant over HTTP and shares each database, and a job continues when an assistant disconnects. See [security requirements](../../SECURITY.md).

## Roadmap

Stages are listed in planned order.

| Stage | Completion evidence |
| --- | --- |
| Foundation | Cargo workspace, synthetic routing contract, build, format, tests and CI configuration |
| Financial model | Exact money, currency, signed direction, dates and tested invariants |
| CSV statements | One deterministic reader for any bank's column layout, checked against independently calculated transactions. Anything a file leaves unclear is confirmed by the owner, never guessed |
| PDF evidence | Read balances, period and masked account identity from a paired PDF without AI. Reconcile them with the CSV and flag contradictions without silent changes |
| File intake | Workspaces, authorized folders, exact duplicate filtering and matching each CSV to its PDF by content |
| OFX | Validated credit card exports that keep the bank's own transaction IDs and never invent one, tested against independent readers and a manual Actual Budget import of synthetic data |
| Persistence | SQLite migrations, revisions, duplicate handling, incremental exports, checkpoints and recovery tests |
| MCP | Bulk jobs, progress, counts for each statement, review status and exports through a local server |
| Review | The owner answers open questions through the assistant, and each answer is checked before it counts |
| AI | PDF-only statements and suggested matches for unknown CSV columns through local and optional cloud adapters, with privacy and outage tests |
| Homelab | Docker, authenticated remote access, deployment documentation, recovery and performance measurements |
| Release | License, contribution terms, security review and acceptance gates approved |

Some limits follow from this order.

- Export needs account identity, a statement period and a verified balance. A CSV statement rarely has all of these, so they come from the paired PDF. For a CSV alone, the owner copies them from the statement into a form.
- A PDF without a CSV needs an [AI model](../ai/README.md) that the owner chose.
- A transaction that differs between a CSV and its PDF stays blocked. The owner downloads the files again.

Performance targets on two cores and 2 GB RAM are under 100 MB idle memory, under 1% idle CPU, startup under five seconds and 100,000 CSV rows in under ten seconds with peak memory below 512 MB. The [home server guide](../homelab/README.md#what-it-needs) lists the measured values, and a test in CI fails when one of them is missed. Measure external inference separately. Installation on a clean host has a ten-minute target.
