# Answering questions

Some statements cannot be exported until you answer a question. StatementProof asks you in the conversation with your assistant, while it exports. A form opens, you fill it in, and the export goes on.

1. You ask your assistant to export your statements.
2. The assistant calls StatementProof, which reads and checks the files.
3. If something is missing, a form opens. It names the files, says what is wrong and lists the questions.
4. StatementProof checks your answers against the statement. If they do not fit, the form opens again, says why, and keeps what you typed.
5. The files are in your outbox, and the assistant tells you how many transactions they hold.

Your answers go from the form to StatementProof. The assistant's AI model does not get them, so it cannot make one up. This is how the Model Context Protocol describes a form. StatementProof cannot check what the program that shows it does.

## What to expect

| Your files | Questions |
| --- | --- |
| A CSV and its PDF | Usually none |
| A CSV alone | The last four digits of the account, the first and last day of the statement, and both balances. Copy them from your statement. |
| A PDF alone | Only what the PDF does not show. An [AI model](../ai/README.md) that you chose reads its transactions. |

Some files need one more answer.

| Situation | What the form asks |
| --- | --- |
| The PDF shows several values for the same thing | Which one is right. The form lists each one with its page number. |
| A CSV does not say its currency, or whether the day or the month comes first | That fact |
| A CSV has no line with column names | The names, in the order of the file |
| A CSV has [column names StatementProof does not know](#a-csv-with-unknown-column-names) | What each column holds |
| The balances cannot show whether a purchase is a positive or a negative number | How the CSV writes a purchase. The form shows some of its transactions. |
| The bank gave one ID to several transactions | Whether to export the statement without the bank's IDs. A finance app skips a transaction whose ID it already has. |
| A CSV was recorded before under another account number | Whether to record it again. The earlier statement stays, so do not import its file, or delete its transactions if you did. |

StatementProof tries both ways to read the amounts, and usually only one of them adds up. It asks how the CSV writes a purchase only when both add up, or when your balances turn most purchases into payments. Two balances typed in the wrong order do that.

An answer belongs to exactly the files it was given for, in one workspace. A new download of the same statement has to be answered again. If the files change while the form is open, your answer is not used and a new form opens.

## Skipping a question

Decline a form to leave its statement for later. Cancel it to stop all questions of this export. Nothing is saved, and every other statement is still exported. The next export asks again.

You can also add the missing PDF or CSV to the folder and export again. That often answers everything.

## What an answer cannot do

- **A value the PDF states clearly** cannot be replaced. When it shows several account numbers, you can choose only one of those.
- **A transaction that differs between the CSV and the PDF** is shown, but cannot be approved. Download both files again.
- **A transaction that AI read from a PDF** cannot be edited. Let AI [read the PDF again](#a-pdf-that-ai-read-wrong), or add the CSV.
- **A missing posting date** is decided for the whole workspace by the setting `missing_posting_dates`.

At the end, one more form without questions names the files that no answer can fix, and the transactions that differ.

It also names two statements that do not follow each other, because the balance at the end of one is not the balance at the start of the next. Usually a statement between them was never downloaded. Both are exported all the same, and the form says so once. After that, only your assistant mentions the missing days, until you add the statement.

An answer about the values of a statement cannot be taken back, so compare it with your statement first. The check finds one wrong balance, because the values no longer add up. It cannot find wrong account digits before the PDF is there, wrong days that cover the same transactions, or two balances that are wrong by the same amount. In a month with more payments than purchases, it can also miss two balances in the wrong order.

## A CSV with unknown column names

Every bank names its columns differently, and in its own language. When StatementProof does not know the names, the form lists each column with its name and the value from the first row. You choose what it holds, such as the posting date or the amount, or that StatementProof does not need it.

Some choices are already made. They come from a file with the same names that you matched before, from an [AI model](../ai/README.md) if you chose one, or from names StatementProof knows. They are only suggestions, and nothing is read with them until you send the form. Compare each one with its example.

A statement needs a date, a description, and either one amount or a debit and a credit. A match is refused when no row can be read with it. Afterwards the CSV goes through the same checks as any other. Swapped amounts show up as a balance that does not add up. Swapped dates show up as rows that were posted before they were made, or as a posting date that the PDF does not prove.

If a match was wrong, choose to take your earlier answers about the CSV back. The next form offers that as long as the statement is not recorded. It includes the currency and the order of day and month.

## A PDF that AI read wrong

When the transactions that AI read do not agree with the PDF, the form says what is wrong and offers to let AI read the PDF again. That forgets the first reading. It helps most after you chose another model, and the same PDF is read again three times at most until you restart. A statement that is already recorded is never read again.

## An assistant without forms

Forms are a part of the Model Context Protocol called elicitation. Not every assistant shows them. When yours does not, the export reports the question as `not_possible`, and the statement waits.

You can let the assistant ask you in the conversation instead. Add this table to the [configuration file](../settings/README.md) and restart.

```toml
[assistant]
may_pass_answers = true
```

It is off by default because it gives up two protections.

- **Your answers reach the company that runs the assistant's model.** That includes your balances, the days of the statement and the last four digits of the account. So do the names of the files and of unknown columns.
- **The assistant writes your answers down for you.** It could mishear one or make one up. The balances must still add up, so most mistakes are refused. Wrong account digits and some wrong days are not noticed.

Transactions stay out of the conversation in both cases. An assistant that shows forms still uses them.
