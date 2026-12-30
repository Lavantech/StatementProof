# Settings

StatementProof reads one file, `~/.config/statementproof/config.toml`. [`statementproof setup`](../setup/README.md) creates it. For another file, add `--config` and its path to a command, or set the variable `STATEMENTPROOF_CONFIG`. Restart your assistant after a change.

```toml
[workspaces.personal]
statements = ["/Users/you/StatementProof/statements"]
outbox = "/Users/you/StatementProof/exports"
state = "/Users/you/.local/share/statementproof/personal"
```

Use full paths. An unknown setting is refused, so a spelling mistake cannot pass unnoticed. Only this file can change a setting, never the assistant.

## Workspaces

A workspace keeps its own statements, exports and database, so personal and business accounts stay apart. Each one has its own table. Its name uses `a` to `z`, `0` to `9`, `-` and `_`, and the assistant sees it. Do not put an account number in it.

| Setting under `[workspaces.<name>]` | Meaning |
| --- | --- |
| `statements` | Folders with your PDF statements. StatementProof only reads them, and leaves other files alone. |
| `outbox` | Folder for exported files |
| `state` | Folder for the database |
| `retention` | `"persistent"`, the default, `"stateless"`, or `{ hybrid = { days_after_export = 30 } }`. See [storage and trust](../architecture/README.md#storage-and-trust). |
| `export_formats` | Which files an export writes when you name no format: any of `"ofx"`, `"csv"` and `"xlsx"`. `["ofx"]` by default. See [exports](../exports/README.md). |
| `missing_posting_dates` | `"block_export"`, the default, sends a statement without posting dates to review. `"use_transaction_dates"` uses the transaction dates instead. |
| `ai` | Which model reads the transactions from your PDFs: `"local"`, `"cloud"` or `"cloud_with_full_text"`. Nobody by default, and then nothing can be exported. See [using AI](../ai/README.md). |

## Other tables

| Table | Meaning |
| --- | --- |
| `[ai.local]` and `[ai.cloud]` | The [models](../ai/README.md#choose-a-model) that a workspace can use |
| `[assistant]` | `may_pass_answers` lets an [assistant without forms](../questions/README.md#an-assistant-without-forms) ask you in the conversation. `false` by default. |
| `[server]` | The address and the key of a [home server](../homelab/README.md#settings-under-server) |
