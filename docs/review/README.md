# Review page

Some statements cannot be exported until you answer a question. The review page shows each of them, with what the files say and what is missing. It runs on your computer, only your computer can open it, and it asks for your password. A [home server](../homelab/README.md) offers the same page to your other devices.

An AI assistant cannot answer for you. The assistant's tools have no way to approve or change anything, and the page is a separate program.

## Set it up

1. Add a `review` table to the [configuration file](../mcp/README.md#set-it-up). Use the full path of a file that does not exist yet, outside every folder your assistant can read.

   ```toml
   [review]
   password_file = "/Users/you/Private/statementproof-password"
   ```

2. Choose a password of at least 12 characters. Do this yourself in a terminal, never through an assistant.

   ```sh
   statementproof password --config /full/path/to/statementproof.toml
   ```

3. Open the page, then go to the address it prints.

   ```sh
   statementproof review --config /full/path/to/statementproof.toml
   ```

Press Ctrl+C to stop it. You can leave it open while an assistant processes statements.

| Setting | Meaning |
| --- | --- |
| `password_file` | File for a hash of the password. The password itself is never written. |
| `port` | Port on your computer, 8420 by default |

To change the password, run step 2 again. It asks for the current one first. If you forgot it, delete the password file and choose a new password. Your statements and decisions are not affected.

You stay signed in until you have done nothing for 15 minutes, sign out, or stop the program. After five wrong passwords, signing in pauses for a minute.

## What you can answer

| Situation | What the page asks |
| --- | --- |
| A CSV without a PDF | The last four digits of the account, the first and last day of the statement, and both balances. Copy them from your statement. |
| A PDF that does not show a value, or shows several | That value. When there are several, the page lists each one with its page number. |
| A CSV that is unclear | The currency, the order of day and month, how a purchase is written, or the names of the columns when the file has none |
| A CSV with [unknown column names](#a-csv-with-unknown-column-names) | What each column holds |
| Equal balances at the start and the end, after you said how the CSV writes a purchase | Whether the amounts are the right way round. The page shows some of them. |
| One bank ID for several transactions | Whether to export the statement without the bank's IDs. A finance app skips a transaction whose ID it already has. |
| A CSV that was recorded before under another account number | Whether to record it again. The earlier statement stays, so do not import its file, or delete its transactions if you did. |

The page checks your answer before it saves anything. The opening balance and the transactions must add up to the closing balance. When they do not, nothing is saved and the page says why. When they do, the statement is recorded, and it is part of the next export.

An answer belongs to exactly the files you looked at, in one workspace. A new download of the same statement has to be answered again. If something changed after you opened the page, your answer is refused and you see the current version.

## What was left out

The start page lists what no statement holds. It names each file that StatementProof cannot open, and each CSV with rows that no statement covers, with the days of those rows. A CSV often covers more days than its PDF. Add the PDF for the other days, and the rows are used.

## What you cannot answer

- **A value the PDF states clearly** cannot be replaced. When it shows several account numbers, you can choose only one of those.
- **A transaction that differs between the CSV and the PDF** is shown, but cannot be approved. Download both files again.
- **A transaction that AI read from a PDF** cannot be edited. Let AI [read the PDF again](#a-pdf-that-ai-reads), or add the CSV.
- **A missing posting date** is decided for the whole workspace by the setting `missing_posting_dates`.

An answer about the values of a statement cannot be taken back, so compare it with your statement first. The check finds one wrong balance, because the values no longer add up. It cannot find wrong account digits before the PDF is there, wrong days that cover the same transactions, or two balances that are wrong by the same amount.

## A CSV with unknown column names

Every bank names its columns differently, and in its own language. When StatementProof does not know the names, the page lists each column with its name and the value from the first row. You choose what it holds, such as the posting date or the amount, or that StatementProof does not need it.

Some choices are already made. They come from a file with the same names that you matched before, from an [AI model](../ai/README.md) if you chose one, or from names StatementProof knows. They are only suggestions, and nothing is read with them until you select **Check and save**. Compare each one with its example.

A statement needs a date, a description, and either one amount or a debit and a credit. A match is refused when no row can be read with it. Afterwards the CSV goes through the same checks as any other. Swapped amounts show up as a balance that does not add up. Swapped dates show up as rows that were posted before they were made, or as a posting date that the PDF does not prove.

If a match was wrong, open the statement and select **Answer again**. That takes back your answers about the CSV, including the currency and the order of day and month. It works as long as the statement is not recorded.

## A PDF that AI reads

A PDF without a CSV waits until an [AI model](../ai/README.md) has read it. The start page then offers **Read with AI**, which does the same as asking your assistant to process the statements.

When the transactions that AI read do not agree with the PDF, the page of the statement says what is wrong. **Read again with AI** forgets that reading and asks the model again. This helps most after you chose another model. A statement that is already recorded is never read again.

If the PDF does not show a value, such as the closing balance, the page asks you for it after the reading.

## Look at transactions and choose categories

Each recorded statement has a page with its transactions and whether they were exported.

You can sort transactions into your own categories. List them in the workspace's table of the configuration file.

```toml
categories = ["Groceries", "Rent", "Eating out"]
```

Every transaction starts as Unknown and stays so until you choose. When a correction changes a transaction, it is Unknown again. A category that you remove from the list counts as Unknown. Categories stay in StatementProof's database. They are not part of the OFX file, and the assistant does not see them.

## A workspace that stores nothing

With `retention = "stateless"`, decisions last as long as the program that took them. The review page and the assistant are two programs, so an answer on the page does not reach the assistant. Use another retention mode for a workspace that needs review.
