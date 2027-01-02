# Settings

StatementProof works without a configuration file. Write one to choose other places, other export formats or a [home server](../homelab/README.md). It reads `~/.config/statementproof/config.toml`, or the folder of the variable `XDG_CONFIG_HOME` instead of `~/.config`. For another file, add `--config` and its path to a command, or set the variable `STATEMENTPROOF_CONFIG`. Restart your assistant after a change.

This file says what StatementProof does without one. The folders have to exist.

```toml
statements = []
state = "/Users/you/.local/share/statementproof"
```

Use full paths. An unknown setting is refused, so a spelling mistake cannot pass unnoticed. Only this file can change a setting, never the assistant. There is no setting for the AI model, because your [assistant](../ai/README.md) is the one that reads.

## Folders and exports

| Setting | Meaning |
| --- | --- |
| `statements` | Folders with your PDF statements that StatementProof may read without asking. It leaves other files alone. You can leave this out and [permit a folder in the conversation](../mcp/README.md#the-folder). |
| `outbox` | Folder for exported files. Leave it out to [choose it in the conversation](../exports/README.md#where-the-files-go). With it, StatementProof never asks, and only this file can change the folder. |
| `state` | Folder for the database. No other folder may contain it or be inside it. |
| `retention` | `"persistent"`, the default, `"stateless"`, or `{ hybrid = { days_after_export = 30 } }`. See [storage and trust](../architecture/README.md#storage-and-trust). |
| `export_formats` | Which files an export writes when you name no format: any of `"ofx"`, `"csv"` and `"xlsx"`. `["ofx"]` by default. See [exports](../exports/README.md). |
| `tesseract` | The full path of the program Tesseract, which reads [scanned statements](../questions/README.md#a-scanned-statement). Leave it out and StatementProof looks for `tesseract` in the usual folders. |
| `missing_posting_dates` | `"block_export"`, the default, sends a statement without posting dates to review. `"use_transaction_dates"` uses the transaction dates instead. |

These tables come after the settings above.

| Table | Meaning |
| --- | --- |
| `[assistant]` | `may_pass_answers` lets an [assistant without forms](../questions/README.md#an-assistant-without-forms) ask you in the conversation. `false` by default. |
| `[server]` | The address and the key of a [home server](../homelab/README.md#settings-under-server) |

## Keep accounts apart

Personal and business statements can have their own folders, exports and history. Write a second configuration file with other folders for `outbox` and `state`, and add StatementProof to your assistant a second time under another name. Take the `command` from the entry that `statementproof setup` shows.

```json
{
  "mcpServers": {
    "statementproof-business": {
      "command": "statementproof",
      "args": ["mcp", "--config", "/Users/you/.config/statementproof/business.toml"]
    }
  }
}
```
