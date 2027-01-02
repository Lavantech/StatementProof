# Answering questions

Some statements cannot be exported until you answer a question. StatementProof asks you in the conversation with your assistant, while it exports. A form opens, you fill it in, and the export goes on.

1. You ask your assistant to export your statements.
2. The assistant [reads the pages](../ai/README.md) with names and amounts hidden, and StatementProof checks what it read.
3. If something is missing, a form opens. It names the PDF, says what is wrong and lists the questions.
4. StatementProof checks your answers against the statement. If they do not fit, the form opens again, says why, and keeps what you typed.
5. The files are in [the folder you chose](../exports/README.md#where-the-files-go), and the assistant tells you how many transactions they hold.

Your answers go from the form to StatementProof. The assistant's AI model does not get them, so it cannot make one up. This is how the Model Context Protocol describes a form. StatementProof cannot check what the program that shows it does.

## What to expect

The first export asks where to save the files. Most statements need no other answer. Your [assistant](../ai/README.md) finds the transactions, and StatementProof reads the rest from the PDF. The forms open after all pages were read, so you are asked once.

| Situation | What the form asks |
| --- | --- |
| The PDF does not show a value, such as the currency | That value. Copy it from your statement. The currency is asked once for a card. |
| The PDF shows several values for the same thing | Which one is right. The form lists each one with its page number. |
| The PDF does not prove which amounts are payments | Whether purchases and payments are the right way round. The form lists the transactions in question. |
| The bank gave one ID to several transactions | Whether to export the statement without the bank's IDs. A finance app skips a transaction whose ID it already has. |
| The PDF is a scan | Whether everything is the same [on the paper](#a-scanned-statement) |
| The transactions that AI read do not agree with the PDF | Whether to let AI [read the PDF again](#a-pdf-that-ai-read-wrong) |

The two balances usually prove which amounts are purchases and which are payments. They cannot when a PDF marks no payment and two amounts are exactly the same, such as a purchase of 50.00 and a payment of 50.00. Only then the form asks.

An answer belongs to exactly the PDF it was given for. A new download of the same statement has to be answered again, unless the file is identical. If the PDF changes while the form is open, your answer is not used and a new form opens.

## Skipping a question

Decline a form to leave its statement for later. Cancel it to stop all questions of this export. Nothing is saved, and every other statement is still exported. The next export asks again.

## What an answer cannot do

- **A value the PDF states clearly** cannot be replaced, except on a scan. When it shows several account numbers, you can choose only one of those.
- **A transaction that does not agree with the PDF** is shown, but cannot be approved or edited. Let AI [read the PDF again](#a-pdf-that-ai-read-wrong).
- **A missing posting date** is decided for every statement by the setting `missing_posting_dates`.

At the end, one more form without questions names the files that no answer can fix, and the transactions that differ.

It also names two statements that do not follow each other, because the balance at the end of one is not the balance at the start of the next. Usually a statement between them was never downloaded. Both are exported all the same, and the form says so once. After that, only your assistant mentions the missing days, until you add the statement.

An answer about the values of a statement cannot be taken back, so compare it with your statement first. The check finds one wrong balance, because the values no longer add up. It cannot find wrong account digits, wrong days, or two balances that are wrong by the same amount.

## A PDF that AI read wrong

When the transactions that AI read do not agree with the PDF, the assistant is told and reads it a second time by itself. If they still do not agree, or the assistant could not read every page, the form says what is wrong and offers to let AI read the PDF again. That forgets the earlier reading. It helps most after you chose another model in your assistant, and you can ask for it three times until you restart. A statement that is already recorded is never read again.

## A scanned statement

Download the original PDF from your bank when you can. It is read exactly, in milliseconds and mostly without a question.

A scan holds only pictures. StatementProof turns them into text on your computer with the free program [Tesseract](https://tesseract-ocr.github.io/), and the pictures go nowhere. Install it once.

| System | Command |
| --- | --- |
| macOS | `brew install tesseract` |
| Debian and Ubuntu | `sudo apt install tesseract-ocr` |

Any program can misread a scan, and a wrong digit in a date or an account number still adds up. So a form shows the account, the days, both balances and every transaction that was read. Compare them with the paper, correct the values that are different, and confirm. Nothing of a scan is exported before that. You cannot correct a transaction. When one is wrong, scan the paper again.

- Scan whole pages, upright, one page per picture, with 300 dpi or more. Less than about 200 dpi is refused.
- A page with many transactions takes a few seconds. With many scans, the assistant calls StatementProof several times until all of them are read.
- A scan needs a form. An [assistant without forms](#an-assistant-without-forms) cannot pass on this answer, because it would have to see your transactions.

## An assistant without forms

Forms are a part of the Model Context Protocol called elicitation. Not every assistant shows them. When yours does not, the export reports the question as `not_possible`, and the statement waits.

You can let the assistant ask you in the conversation instead. Add this table to the [configuration file](../settings/README.md) and restart.

```toml
[assistant]
may_pass_answers = true
```

It is off by default because it gives up two protections.

- **Your answers reach the company that runs the assistant's model.** That includes your balances, the days of the statement and the last four digits of the account. So do the names of the files.
- **The assistant writes your answers down for you.** It could mishear one or make one up. The balances must still add up, so most mistakes are refused. Wrong account digits and some wrong days are not noticed.

Transactions stay out of the conversation in both cases. An assistant that shows forms still uses them.
