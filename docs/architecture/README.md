# Architecture

SyncEngine is a private Rust Cargo workspace. The first supported workflow will convert local Wealthsimple Canada credit card statements to verified OFX through MCP. Browser acquisition is a separate future package. Users will be able to use the processor without it.

## What runs today

```text
tests/source_selection_contract.rs (synthetic adapter)
    ├── syncengine-application (FormatDetector, plan_extraction)
    └── syncengine-domain (SourceFormat, ExtractionPlan, ReviewReason,
        Money, Currency, Date, Transaction)
          ▲
          └── syncengine-application depends on domain
```

Production behavior today is deterministic source selection and the financial types, which no reader fills in yet. A future bank adapter will implement the detection port. Source selection accepts an already associated and deduplicated group of formats. It cannot authorize any financial action. See the [contract](../domain/README.md).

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
| Wealthsimple CSV | Deterministic versioned reader and independently checked expected transactions |
| PDF evidence | Read balances, period and masked account identity from a paired PDF without AI. Reconcile them with the CSV and flag contradictions without silent changes |
| File intake | Workspaces, authorized folders, exact duplicate filtering and matching each CSV to its PDF by content |
| OFX | Validated credit card exports with transaction IDs that stay the same on every export, tested against independent readers and a manual Actual Budget import of synthetic data |
| Persistence | SQLite migrations, revisions, deduplication, checkpoints and recovery tests |
| MCP | Bulk job, preview, review status and export workflow |
| Review | Authenticated resolution, revalidation and optional categorization |
| AI | PDF-only statements through local and optional cloud adapters, with privacy and outage tests |
| Homelab | Docker, authenticated remote access, deployment documentation, recovery and performance measurements |
| Release | License, contribution terms, security review and acceptance gates approved |

Some limits follow from this order.

- Export needs account identity, a statement period and a verified balance. The Wealthsimple CSV has none of these, so they come from the paired PDF. Once Review exists, a person can also confirm them. A CSV alone cannot be exported before then.
- PDF-only statements cannot be processed until the AI stage.
- The OFX stage exports one statement at a time. Incremental exports wait for Persistence.
- An account blocked by uncertainty stays blocked until Review exists.

Performance targets for later measurement on two cores and 4 GB RAM include under 100 MB idle memory, under 1% idle CPU, startup under five seconds and 100,000 CSV rows in under ten seconds with peak memory below 512 MB. Measure external inference separately. Test installation on a clean host against a ten-minute target.
