# MCP server

StatementProof runs on your computer and answers an AI assistant through the [Model Context Protocol](https://modelcontextprotocol.io/). The assistant starts it and talks to it over standard input and output. It opens no network port. To reach it from other devices, set up a [home server](../homelab/README.md) instead. It calls no other service unless you choose an [AI model](../ai/README.md) for PDFs without a CSV.

You can ask your assistant, for example, "process my new statements and export them". The assistant can start the work, follow its progress and write OFX files into your outbox. It cannot see a transaction, and it cannot approve or change one.

## Set it up

1. Build the program from the repository root. The result is `target/release/statementproof`.

   ```sh
   cargo build --release --locked --package statementproof-program
   ```

2. Create one folder for your statements, one for exports and one for StatementProof's own state. None of them may contain another. Keep all of them outside any folder your assistant can read.
3. Write a configuration file, also outside those folders. Use full paths.

   ```toml
   [workspaces.personal]
   statements = ["/Users/you/Private/statements"]
   outbox = "/Users/you/Private/exports"
   state = "/Users/you/Private/statementproof-state"
   ```

4. Add the program to your assistant's MCP settings. Most assistants use this form.

   ```json
   {
     "mcpServers": {
       "statementproof": {
         "command": "/full/path/to/statementproof",
         "args": ["mcp", "--config", "/full/path/to/statementproof.toml"]
       }
     }
   }
   ```

If the program does not start, run the same command in a terminal. It names the folder, workspace or setting that is wrong.

### Settings

Each workspace has its own table. A name uses `a` to `z`, `0` to `9`, `-` and `_`, and the assistant sees it. Do not put an account number in it. An unknown setting is refused, so a spelling mistake cannot pass unnoticed.

| Setting | Meaning |
| --- | --- |
| `statements` | Folders with your CSV and PDF files. StatementProof only reads them. |
| `outbox` | Folder for OFX files |
| `state` | Folder for the database |
| `retention` | `"persistent"`, the default, `"stateless"`, or `{ hybrid = { days_after_export = 30 } }`. See [storage and trust](../architecture/README.md#storage-and-trust). |
| `categories` | Your own list of [categories](../review/README.md#look-at-transactions-and-choose-categories). Empty by default. |
| `missing_posting_dates` | `"block_export"`, the default, sends a statement without posting dates to review. `"use_transaction_dates"` uses the transaction dates instead. Only this file can change it, never the assistant. |
| `ai` | Which model reads a PDF without a CSV and suggests what unknown CSV columns mean: `"local"`, `"cloud"` or `"cloud_with_full_text"`. Nobody by default. See [using AI](../ai/README.md). |

The [review page](../review/README.md#set-it-up) has its own table, `review`. The models have the tables `ai.local` and `ai.cloud`, and a [home server](../homelab/README.md#settings-under-server) has the table `server`.

## What the assistant sees

Everything in an answer reaches the assistant, and usually the company that runs its model. So answers hold only the fields below. They never hold a merchant, an amount, a balance, an account number, a file name, a folder or a transaction date.

An assistant that can read files on your computer could open your statements, exports or database directly. StatementProof cannot prevent that. Keep the folders outside its reach.

### `list_statements`

Counts the files of every workspace and lists its recorded statements. It takes no input and changes nothing. `workspaces` holds one entry per workspace.

| Field | Meaning |
| --- | --- |
| `workspace` | Name from the configuration file |
| `files` | The counts below |
| `csv_with_pdf`, `csv_without_pdf`, `pdf_without_csv` | Statements by the files that belong to them |
| `needs_review` | Groups of files that cannot be paired or read |
| `exact_copies` | Files left out because another file has the same content |
| `refused` | Files that could not be opened, for example because they are too large |
| `other` | Files in formats StatementProof does not read |
| `recorded_statements` | One entry per recorded statement, with the fields below |
| `first_day`, `last_day` | Statement period |
| `transactions` | Number of transactions, or null once their details were forgotten |
| `not_exported` | How many of them wait for an export, or null |

### `process_statements`

Starts to process every statement of a workspace in the background. If an earlier job was interrupted, it continues that one, unless statements were added since. Then it starts a new job for all of them. If a job is running, it returns that one. A PDF without a CSV is read by the model you chose, never by the assistant.

Input: `workspace`, needed only when there are several.

| Field | Meaning |
| --- | --- |
| `workspace` | Name of the workspace |
| `job_id` | Random name of the job, for the next two tools |
| `total` | Number of statements in the job |
| `is_continued` | Whether the job had started before |
| `leaves_out_new_files` | Whether statements were added after the running job started. Call the tool again once that job is finished. |

### `get_status`

Reports the progress and results of a job. It changes nothing.

Input: `workspace`, and `job_id`. Without a job ID it reports the latest job.

| Field | Meaning |
| --- | --- |
| `workspace`, `job_id`, `total` | As above |
| `state` | `running`, `interrupted` or `finished` |
| `finished` | Statements done so far |
| `recorded`, `unchanged`, `corrected`, `needs_review` | Results of the finished statements |
| `stopped_by` | Why an interrupted job stopped, as one of the [errors](#errors) below. It is empty after a restart of the program. |

### `list_review_items`

Lists the statements of a job that wait for you. It changes nothing. The assistant can tell you the reason, but only you can resolve it, on the [review page](../review/README.md).

Input: the same as `get_status`.

| Field | Meaning |
| --- | --- |
| `workspace`, `job_id` | As above |
| `items` | One entry per statement, with the fields below |
| `item` | Position of the statement in the job, from 1 |
| `causes` | Reason codes, explained under [review causes](../domain/README.md#review-causes) |
| `rows_left_out` | Number of CSV rows that no statement covers now. The review page lists the files. |
| `files_not_opened` | Number of files StatementProof cannot open. The review page names them. |

### `export_ofx`

Writes an OFX file into the outbox for each recorded statement. Statements that need review are left out, and they do not hold back the others.

Input: `workspace`, and `scope`. The scope `new_and_corrected`, the default, leaves out every transaction exported before. `everything` repeats them.

| Field | Meaning |
| --- | --- |
| `workspace` | Name of the workspace |
| `exports` | One entry per statement with something to export, with the fields below |
| `first_day`, `last_day` | Statement period |
| `transactions` | Number of transactions in the file, 0 if there is a problem |
| `problem` | Null, or why there is no file |

| Problem | Meaning |
| --- | --- |
| `details_forgotten` | Retention removed the transactions of this statement |
| `file_failed_its_check` | The file did not read back the same, so it was not published |
| `file_name_taken` | The outbox has a different file with that name |
| `outbox_unavailable` | The outbox could not be written |

### Errors

A call that cannot be answered returns one field, `error`.

| Error | Meaning |
| --- | --- |
| `workspace_required` | There are several workspaces, so the call must name one |
| `unknown_workspace` | The configuration has no workspace with that name |
| `no_job_yet` | Nothing was processed in this workspace yet |
| `unknown_job` | This workspace has no job with that ID |
| `too_many_files` | The statement folders hold more than 10,000 files and folders |
| `state_unavailable` | The database could not be read or written. The disk may be full. |
| `state_damaged` | The database holds something StatementProof cannot understand |
| `state_changed_meanwhile` | Another program changed the database at the same time. Try again. |
| `internal` | A fault in StatementProof |

A call with an unknown input or value is refused with a short text instead.

## Look at the transactions yourself

The assistant only ever gives you counts and dates. The [review page](../review/README.md) shows the transactions of every recorded statement, and lets you resolve the ones that wait.
