# Tools for the assistant

StatementProof answers an AI assistant through the [Model Context Protocol](https://modelcontextprotocol.io/). This page lists every tool, every field of an answer and every error. The [setup](../setup/README.md) explains how to connect an assistant.

| Tool | What it does |
| --- | --- |
| [`export_statements`](#export_statements) | Processes every statement, asks you for what is missing and writes the files |
| [`read_pages`](#read_pages) | Gives the assistant the pages it has to read, and takes what it read. Most requests need only these two and the next one. |
| [`ask_for_folder`](#ask_for_folder) | Asks you whether StatementProof may read a folder |
| [`ask_where_to_save`](#ask_where_to_save) | Asks you where the exported files go. It does not exist when your configuration file [says so already](../settings/README.md#folders-and-exports). |
| [`list_statements`](#list_statements) | Counts the files and lists the recorded statements |
| [`answer_questions`](#answer_questions) | Passes on your answers. It exists only when you [allow it](../questions/README.md#an-assistant-without-forms). |

No tool can approve a statement, change a transaction or change a setting. The assistant can name a folder, but only you can permit it, for reading as well as for saving.

## What the assistant sees

Everything in an answer reaches the assistant, and usually the company that runs its model. So answers hold only the fields below. They never hold a merchant, an amount, a balance, an account number or a file name. The folder of your exported files stands in the result of an export, so that the assistant can tell you where they are. Your home folder is shown as `~`, because its path holds your user name. A folder to read or to save in also stands in the question about it, when the assistant shows no forms. On a page to read, [codes stand in their place](../ai/README.md#what-the-assistant-sees-of-a-page). The dates on a page are readable, and the other answers name only the first and last day of a statement and of the days without one.

A [form](../questions/README.md) shows more, such as file names, balances and the transactions that differ. It is for you and not for the model. The assistant's program shows it and sends your answer to StatementProof. With `may_pass_answers`, the questions and your answers reach the model instead. Transactions still do not.

An assistant that can read files on your computer could open your statements, exports or database directly. StatementProof cannot prevent that. Do not give it access to these folders.

## The folder

`read_pages`, `export_statements` and `answer_questions` take a `folder`: the full path of a folder with statements, or one that starts with `~/`. They look only into this folder and its subfolders. Without it, they use every permitted folder. An export also holds statements that were recorded from another folder and not exported yet.

A folder needs your permission once. Folders in the [configuration file](../settings/README.md) have it already.

### `ask_for_folder`

Asks you whether StatementProof may read a folder, and remembers a yes. When the assistant shows forms, the question opens in a form, and only your click on it counts. Otherwise the assistant has to ask you in the conversation.

| Input | Meaning |
| --- | --- |
| `folder` | The full path of the folder |
| `user_agreed` | Whether you said yes in the conversation. It counts only when no form can be shown, and only after this tool returned the question. |

| Field | Meaning |
| --- | --- |
| `permission` | `given`, `refused`, or `ask_the_user` when no form can be shown |
| `question` | What the assistant has to ask you, with the real path of the folder. Only with `ask_the_user`. |

`statementproof folders` lists the folders you permitted, and `statementproof folders --forget` with a path takes a permission back. That works at once, also for an assistant that is running.

### `ask_where_to_save`

Asks you where StatementProof saves the exported files, and remembers the answer for all later exports. The first export needs it. Name a folder in the conversation at any time to choose another one.

- **You named no folder.** The form asks for one and suggests `~/StatementProof/exports`, or the folder you chose before.
- **You named one.** The form shows its real path, and you only confirm it. The assistant cannot do that for you, because it could have misheard the folder or read it somewhere.

A folder that does not exist yet is created, together with the folders above it, and only you can open it. A folder that exists keeps its files and its rights. It can be the folder of your statements or one inside it. The files that StatementProof saves there are not counted as `not_pdf`.

| Input | Meaning |
| --- | --- |
| `folder` | The full path of the folder, when you named one |
| `user_agreed` | Whether you agreed or named the folder in the conversation. It counts only when no form can be shown, and only after this tool returned the question. |

The answer has the same fields as the one of [`ask_for_folder`](#ask_for_folder). `statementproof folders` shows the folder.

### `list_statements`

Counts the files in every permitted folder and lists the recorded statements. It takes no input and changes nothing.

| Field | Meaning |
| --- | --- |
| `files` | The counts below |
| `pdf` | PDF files that StatementProof could open. Exact copies are not counted here. |
| `exact_copies` | PDF files left out because another one has the same content |
| `not_opened` | PDF files that could not be opened, for example because they are too large |
| `not_pdf` | Other files. StatementProof reads only PDF statements and leaves these alone. Its own exports are not counted. |
| `recorded_statements` | One entry per recorded statement, with the fields below |
| `first_day`, `last_day` | Statement period |
| `transactions` | Number of transactions, or null once their details were forgotten |
| `not_exported` | How many of them are in no exported file that still exists, or null |
| `statement_gaps` | One entry for each two recorded statements that do not follow each other, with the fields below |
| `reason` | `statement_missing` or `balances_contradict` |
| `first_day`, `last_day` | The days without a statement. For `balances_contradict`, the last day of the earlier statement and the first day of the next one |

The closing balance of a statement should be the opening balance of the next one. When it is not, and there are days between the two, a statement is probably missing. Without days between them, the two statements contradict each other. Neither holds back an export.

### `read_pages`

The assistant reads the statements with this tool. The first call has no input and returns pages. Each following call passes on what the assistant read on them and returns the next pages, until `pages` is empty and `pages_left` is 0. StatementProof checks every reading before it keeps it.

| Input | Meaning |
| --- | --- |
| `folder` | The [folder](#the-folder) of the export that waits for the pages |
| `readings` | One entry per page: the `page` as it was named, and its `transactions`, empty when the page has none |
| `first_line`, `last_line` | The lines a transaction is printed on |
| `transaction_date`, `posting_date` | The dates as printed, or null |
| `type` | What the transaction is. `purchase`, `cash_advance`, `interest`, `fee` and `other_charge` raise the debt. `payment`, `refund` and `other_credit` lower it. |
| `description`, `amount` | The words and codes as printed, such as `W5 W6` and `A7` |
| `category` | The spending category as printed, or null when the page prints none |
| `foreign_amount`, `foreign_currency`, `exchange_rate` | Of a purchase or refund in another currency, what the page prints about it, or null |
| `cannot_read` | Pages the assistant looked at and cannot read. Their statements wait for you, unless an earlier answer only lacked a detail such as a foreign amount. |

| Field | Meaning |
| --- | --- |
| `accepted` | How many readings of this call were kept |
| `unknown_pages` | Pages in the call that nobody asked for, for example because the file changed |
| `mistakes` | What is wrong with a reading: the `page`, the number of the `transaction` in it or the `line` on the page, and the `mistake`. All but the last are null when it concerns the whole statement. |
| `pages` | The pages to read next: the name of the `page` and its `lines`, each with its number. A page that comes back has to be read again. |
| `pages_left` | How many more pages follow after these. A [scan](../questions/README.md#a-scanned-statement) that is not turned into text yet counts as one page. |

| Mistake | Meaning |
| --- | --- |
| `lines_not_on_page` | The page has no such lines |
| `lines_used_twice` | Two transactions name the same line |
| `date_not_printed`, `description_not_printed`, `amount_not_printed` | The text is not printed on the named lines |
| `description_cut_short` | Words right beside the description belong to no other field, such as the last word of a name. After two tries the page is accepted as it is. |
| `category_not_printed` | No column on the named lines holds this category |
| `foreign_details_not_printed` | The same for the foreign amount, its currency or the exchange rate, or the charge was named as the foreign amount |
| `foreign_details_left_out` | A line of the transaction, or a free one right below it, names an exchange rate or an amount in another currency, and it is not clear which number is meant. After two tries the page is accepted without it, unless the rate stands on a line of the transaction. |
| `sign_left_out` | A sign such as `CR` stands beside the amount and is missing |
| `transaction_left_out` | StatementProof sees a transaction on this line that the assistant did not name |
| `date_unclear`, `amount_unclear`, `foreign_details_unclear` | The text is printed, but StatementProof cannot read it as a date of this statement, as an amount, or as a foreign currency and its rate |
| `sign_contradicts_type` | The sign lowers the debt, and the type raises it |
| `posted_before_made` | The posting date is before the date the transaction was made |
| `not_a_transaction` | StatementProof cannot find this transaction on the PDF, and others cancel it out |
| `does_not_add_up` | The transactions do not add up to the change between the two balances |

A page is given out three times at most, and a statement whose reading does not add up is read a second time. Then the statement waits for you.

### `export_statements`

Does everything from the files to the export except the reading. It processes every statement, [asks you](../questions/README.md) for what the PDFs leave open, checks your answers, and writes a file into [the folder you chose](#ask_where_to_save) for each recorded statement and format. A statement that still waits is left out and does not hold back the others.

When there is something to save or to ask and you chose no folder yet, it returns `export_folder_required` and saves no file. A chosen folder that you deleted is created again without a question. When that is not possible, for example because its drive is not connected, it returns `export_folder_required` too.

It looks for the files that it saved before. This concerns only the statements whose PDF is in the [folder](#the-folder) of the call, so nothing else comes back. When such a file is gone, it is written again into the folder you chose last. When it still exists, `already_exported` says where.

While pages wait to be read, it exports what is already proven and asks nothing yet. The assistant then calls [`read_pages`](#read_pages) until no page is left, and this tool again.

Input: [`folder`](#the-folder), `scope` and `formats`. The scope `new_and_corrected`, the default, leaves out every transaction that is in an exported file of the same format, also in another folder. A file that is gone does not count. `everything` repeats them. `formats` is a list of `ofx`, `csv` and `xlsx`. Without it, the formats from the configuration are used.

| Field | Meaning |
| --- | --- |
| `exports` | One entry per statement and format with something to export: `first_day` and `last_day` of the statement period, the `format`, the number of `transactions` in the file, `replaces_missing_file`, which is true when an earlier file with some of them is gone, and a `problem` or null |
| `saved_in` | The folder with the files of this export, or null when none was written |
| `already_exported` | The statements that need no new file, counted by format and folder, with the fields below. With the scope `everything` there are none. |
| `format`, `folder` | The format of the files and the folder they were saved in. The folder is null when an older version saved them and did not note it. |
| `statements` | How many statements have their files there |
| `first_day`, `last_day` | The first day of the earliest and the last day of the latest of these statements |
| `waiting` | One entry per statement that still waits: its `causes`, which are [explained here](../domain/README.md#review-causes), the `first_day` and `last_day` of the statement or null when they are not known, and the `question` |
| `pages_to_read` | Pages that the assistant has to read before the export is complete |
| `files_not_opened` | Number of PDF files StatementProof cannot open |
| `files_not_pdf` | Number of files that are not PDF statements |
| `statement_gaps` | Statements that do not follow each other, as in [`list_statements`](#list_statements) |
| `questions` | Only with `may_pass_answers`, and only when the assistant shows no forms. One entry per form, with the fields [below](#answer_questions). |

| Question | Meaning |
| --- | --- |
| `none` | No answer can resolve this. The `causes` say what can. |
| `later` | StatementProof asks after every page was read |
| `not_answered` | You skipped the form. Another export asks again. |
| `not_possible` | This assistant shows no forms |
| `open` | The question is under `questions` |

| Problem | Meaning |
| --- | --- |
| `details_forgotten` | Retention removed the transactions of this statement, and this format does not have all of them yet |
| `details_unreadable` | The database could not give the transactions of this statement, so nothing was written. Try again. |
| `does_not_fit_the_format` | The format cannot hold this statement, for example because an OFX memo takes at most 255 characters and an XLSX cell 32,767 |
| `file_failed_its_check` | The file did not read back the same, so it was not published |
| `file_name_taken` | The folder has a different file with that name |
| `outbox_unavailable` | The folder could not be written |
| `not_recorded` | The file is in the folder, but the database could not note it. The next export writes the same file again. |

### `answer_questions`

Passes on what you said in the conversation and then continues like `export_statements`, with the same result. This tool exists only when the configuration says `may_pass_answers = true`. An answer to a question that was not asked is ignored. After a restart of the program, the questions are asked again.

Input: the `question_id`, `answers`, which holds your answers by their `name`, and the `folder` and `formats` of the export that asked.

| Field in `questions` | Meaning |
| --- | --- |
| `question_id` | Belongs to one PDF. It changes when the PDF or the saved answers change. |
| `about` | The PDF, and what is wrong with it |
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
| `folder_required` | You permitted no folder yet, so the call must name one |
| `folder_not_permitted` | You have not permitted this folder. The assistant can ask you with [`ask_for_folder`](#ask_for_folder). |
| `folder_not_found` | There is no folder with this path on the computer that runs StatementProof |
| `folder_not_readable` | The computer does not let StatementProof read this folder. [Setup](../setup/README.md#when-something-does-not-work) says what helps on macOS. |
| `folder_not_writable` | StatementProof cannot create this folder or save a file in it |
| `folder_in_the_way` | The folder contains, or is inside, the folder of the database |
| `export_folder_required` | You have not chosen where to save the files, or the folder is gone and cannot be created again. The assistant can ask you with [`ask_where_to_save`](#ask_where_to_save). |
| `full_path_required` | The path must start with `/` or `~/` |
| `too_many_files` | The folder, or all permitted folders together, hold more than 10,000 files and folders |
| `state_unavailable` | The database could not be read or written. The disk may be full. |
| `state_damaged` | The database holds something StatementProof cannot understand |
| `state_changed_meanwhile` | Another program changed the database at the same time. Try again. |
| `cancelled` | The assistant ended the call while a form was open |
| `internal` | A fault in StatementProof |

A call with an unknown input or value is refused with a short text instead.
