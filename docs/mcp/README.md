# Tools for the assistant

StatementProof answers an AI assistant through the [Model Context Protocol](https://modelcontextprotocol.io/). This page lists every tool, every field of an answer and every error. The [setup](../setup/README.md) explains how to connect an assistant.

| Tool | What it does |
| --- | --- |
| [`export_statements`](#export_statements) | Processes every statement, asks you for what is missing and writes the files. Most requests need only this one. |
| [`list_statements`](#list_statements) | Counts the files and lists the recorded statements |
| [`process_statements`](#process_statements) | Processes the statements in the background without exporting them |
| [`get_status`](#get_status) | Reports the progress of that |
| [`list_review_items`](#list_review_items) | Lists the statements that wait for you |
| [`answer_questions`](#answer_questions) | Passes on your answers. It exists only when you [allow it](../questions/README.md#an-assistant-without-forms). |

No tool can approve a statement, change a transaction, choose a folder or change a setting.

## What the assistant sees

Everything in an answer reaches the assistant, and usually the company that runs its model. So answers hold only the fields below. They never hold a merchant, an amount, a balance, an account number, a file name or a folder. The only dates are statement periods, and the first and last day of the transactions in a file that waits.

A [form](../questions/README.md) shows more, such as file names, balances and the transactions that differ. It is for you and not for the model. The assistant's program shows it and sends your answer to StatementProof. With `may_pass_answers`, the questions and your answers reach the model instead. Transactions still do not.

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
| `not_exported` | How many of them were never exported in any format, or null |
| `statement_gaps` | One entry for each two recorded statements that do not follow each other, with the fields below |
| `reason` | `statement_missing` or `balances_contradict` |
| `first_day`, `last_day` | The days without a statement. For `balances_contradict`, the last day of the earlier statement and the first day of the next one |

The closing balance of a statement should be the opening balance of the next one. When it is not, and there are days between the two, a statement is probably missing. Without days between them, the two statements contradict each other. Neither holds back an export.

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

Lists the statements of a job that wait for you. It changes nothing. The assistant can tell you the reason, but only you can resolve it. `export_statements` asks you.

Input: the same as `get_status`.

| Field | Meaning |
| --- | --- |
| `workspace`, `job_id` | As above |
| `items` | One entry per statement, with the fields below |
| `item` | Position of the statement in the job, from 1 |
| `causes` | Reason codes, explained under [review causes](../domain/README.md#review-causes) |
| `rows_left_out` | Number of CSV rows that no statement covers now |
| `files_not_opened` | Number of files StatementProof cannot open |

### `export_statements`

Does everything from the files to the export. It processes every statement, [asks you](../questions/README.md) for what the files leave open, checks your answers, and writes a file into the outbox for each recorded statement and format. A statement that still waits is left out and does not hold back the others.

When a job takes longer than 50 seconds, for example because an AI model reads a long PDF, the call returns with the state `running`. The next call goes on.

Input: `workspace`, `scope` and `formats`. The scope `new_and_corrected`, the default, leaves out every transaction exported before in the same format. `everything` repeats them. `formats` is a list of `ofx`, `csv` and `xlsx`. Without it, the formats from the configuration are used.

| Field | Meaning |
| --- | --- |
| `workspace` | Name of the workspace |
| `state` | `finished`, or why nothing more was done: `running` or `interrupted` |
| `stopped_by` | Why an interrupted job stopped, as in `get_status` |
| `exports` | One entry per statement and format with something to export: `first_day` and `last_day` of the statement period, the `format`, the number of `transactions` in the file, and a `problem` or null |
| `waiting` | One entry per statement that still waits: its `causes`, as in `list_review_items`, the `first_day` and `last_day` of its transactions or null, and the `question` |
| `rows_left_out` | One entry per CSV with rows that no statement covers: how many `rows`, and the `first_day` and `last_day` of those rows or null. A CSV often covers more days than its PDF. Add the PDF for the other days, and the rows are used. |
| `files_not_opened` | Number of files StatementProof cannot open |
| `statement_gaps` | Statements that do not follow each other, as in [`list_statements`](#list_statements) |
| `questions` | Only with `may_pass_answers`, and only when the assistant shows no forms. One entry per form, with the fields [below](#answer_questions). |

| Question | Meaning |
| --- | --- |
| `none` | No answer can resolve this. The `causes` say what can. |
| `not_answered` | You skipped the form. Another export asks again. |
| `not_possible` | This assistant shows no forms |
| `open` | The question is under `questions` |

| Problem | Meaning |
| --- | --- |
| `details_forgotten` | Retention removed the transactions of this statement, and this format does not have all of them yet |
| `does_not_fit_the_format` | The format cannot hold this statement, for example because an XLSX cell takes at most 32,767 characters |
| `file_failed_its_check` | The file did not read back the same, so it was not published |
| `file_name_taken` | The outbox has a different file with that name |
| `outbox_unavailable` | The outbox could not be written |
| `not_recorded` | The file is in the outbox, but the database could not note it. The next export writes the same file again. |

### `answer_questions`

Passes on what you said in the conversation and then continues like `export_statements`, with the same result. This tool exists only when the configuration says `may_pass_answers = true`. An answer to a question that was not asked is ignored. After a restart of the program, the questions are asked again.

Input: `workspace`, the `question_id`, `answers`, which holds your answers by their `name`, and the `formats` of the export that asked.

| Field in `questions` | Meaning |
| --- | --- |
| `question_id` | Belongs to one set of files. It changes when the files or the saved answers change. |
| `about` | The files, and what is wrong with them |
| `ask_for` | The questions, with the fields below |
| `name` | Name of the answer |
| `label`, `hint` | The question, and how to answer it |
| `choices` | The possible answers and what each one means. Empty when you can write anything. |
| `suggested` | An answer that is likely or was given before, or empty |
| `is_required` | Whether the statement needs this answer |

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
| `cancelled` | The assistant ended the call while a form was open |
| `internal` | A fault in StatementProof |

A call with an unknown input or value is refused with a short text instead.
