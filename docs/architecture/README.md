# Architecture

SyncEngine is a private Rust Cargo workspace. The first supported workflow will convert local credit card statements from any bank to verified OFX through MCP. Browser acquisition is a separate future package. Users will be able to use the processor without it.

## What runs today

```text
tests/ (contract tests across crates)
    ├── syncengine-csv-statements (CsvStatementReader)
    │     └── depends on statement-text, application and domain
    ├── syncengine-pdf-statements (PdfStatementReader)
    │     └── depends on statement-text, application and domain
    ├── syncengine-statement-files (Workspaces, WorkspaceFolders, OutboxFolder)
    │     └── depends on application and domain
    ├── syncengine-ofx-export (OfxWriter, OfxReader)
    │     └── depends on application and domain
    ├── syncengine-statement-text (parse_cents, parse_date, establish_date_order)
    │     └── depends on application and domain
    ├── syncengine-application (StatementSource, FormatDetector, StatementParser,
    │   EvidenceReader, ExportWriter, ExportReader, Outbox, take_in_statements,
    │   match_statements, plan_extraction, reconcile, VerifiedStatement,
    │   export_statement)
    │     └── depends on domain
    └── syncengine-domain (SourceFormat, ExtractionPlan, ReviewReason, Money,
        Currency, Date, EntryDates, Transaction, StatementPeriod, MaskedAccount,
        AmountOwed, Fingerprint)
```

Production behavior today is file intake from authorized folders, the matching of each CSV to its PDF, deterministic source selection, the financial types, a reader for CSV statements from any bank, a reader for evidence in their paired PDFs, the comparison of the two, and the export of a verified statement as OFX. The readers and the OFX writer work on bytes, and only `syncengine-statement-files` opens or writes files. File intake hands source selection one associated and deduplicated group at a time. It cannot authorize any financial action. See the [contract](../domain/README.md).

## Intended boundaries

Use a modular monolith with application-owned ports. Dependencies point inward. The domain has no dependencies on adapters, I/O, databases or AI. The application coordinates work and owns narrow interfaces. Infrastructure implements those interfaces. A composition root in each application constructs the adapters and supplies policy.

```mermaid
flowchart TD
  MCP[MCP server] --> App[Application use cases]
  Review[Authenticated review] --> App
  App --> Domain[Domain rules and evidence]
  Readers[Bank readers] --> Ports[Application ports]
  Providers[Document AI providers] --> Ports
  Storage[SQLite and local files] --> Ports
  Writer[OFX writer and validator] --> Ports
  App --> Ports
  Ports --> Domain
```

Once implemented, each job follows this sequence.

1. Authorize a workspace and discover local inputs. Fingerprint files, filter exact duplicates and associate complementary sources only when identity and evidence agree.
2. Select a primary transaction source. Parse trusted CSV rows first. Send XLSX to review until a reader exists. Use a paired PDF for missing evidence. Optional AI may propose values within the privacy policy.
3. Normalize with exact arithmetic. Reconcile row evidence, period boundaries, amounts, counts and signed balance changes. A balanced total alone is insufficient.
4. Resolve identity across statements. Apply only unambiguous corrections as new revisions. Queue ambiguous cases for the owner and revalidate their resolutions. Unaffected accounts can proceed.
5. Optionally suggest categories from a workspace vocabulary. Preserve Unknown when uncertain.
6. Export eligible revisions, independently validate the result, then publish atomically. Record successful export membership for future incremental requests.

## Storage and trust

One owner can keep separate personal and business workspaces. Persistent mode keeps minimal provenance, normalized revisions, export history and checkpoints. Hybrid capabilities depend on retained metadata. Stateless mode loses recovery across restarts and needs a supplied baseline for incremental work. A mode switch requires a retention decision.

A durable job uses a fixed manifest and per-item completion state. Commit output and checkpoints together where possible. Advance the cursor only through the contiguous completed prefix. A provider outage pauses affected work. Resume at page or chunk boundaries with context and verify the whole statement. Never switch to cloud processing without explicit policy.

The MCP server will return opaque job references, progress and minimized summaries. Private review must bind an authenticated user's decision to the account, workspace and revision. The assistant cannot approve an extraction. See [security requirements](../../SECURITY.md).

## Roadmap

Stages are listed in planned order.

| Stage | Completion evidence |
| --- | --- |
| Foundation | Cargo workspace, synthetic routing contract, build, format, tests, Rustdoc and CI configuration |
| Financial model | Exact money, currency, signed direction, dates and tested invariants |
| CSV statements | One deterministic reader for any bank's column layout, checked against independently calculated transactions. Anything a file leaves unclear is confirmed by the owner, never guessed |
| PDF evidence | Read balances, period and masked account identity from a paired PDF without AI. Reconcile them with the CSV and flag contradictions without silent changes |
| File intake | Workspaces, authorized folders, exact duplicate filtering and matching each CSV to its PDF by content |
| OFX | Validated credit card exports that keep the bank's own transaction IDs and never invent one, tested against independent readers and a manual Actual Budget import of synthetic data |
| Persistence | SQLite migrations, revisions, deduplication, checkpoints and recovery tests |
| MCP | Bulk job, preview, review status and export workflow |
| Review | Authenticated resolution, revalidation and optional categorization |
| AI | PDF-only statements through local and optional cloud adapters, with privacy and outage tests |
| Homelab | Docker, authenticated remote access, deployment documentation, recovery and performance measurements |
| Release | License, contribution terms, security review and acceptance gates approved |

Some limits follow from this order.

- Export needs account identity, a statement period and a verified balance. A CSV statement rarely has all of these, so they come from the paired PDF. Once Review exists, a person can also confirm them. A CSV alone cannot be exported before then.
- PDF-only statements cannot be processed until the AI stage.
- The OFX stage exports one statement at a time. Incremental exports wait for Persistence.
- An account blocked by uncertainty stays blocked until Review exists.

Performance targets for later measurement on two cores and 4 GB RAM include under 100 MB idle memory, under 1% idle CPU, startup under five seconds and 100,000 CSV rows in under ten seconds with peak memory below 512 MB. Measure external inference separately. Test installation on a clean host against a ten-minute target.
