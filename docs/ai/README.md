# Using AI

AI is off until you choose a model for a workspace. StatementProof then uses it for two things.

- **It reads a PDF without a CSV.** Such a PDF has no rows StatementProof could trust, so a model reads the transactions from it.
- **It suggests what unknown columns mean.** When a CSV has column names StatementProof does not know, a model suggests which column holds the date, the amount and so on. You [confirm or change it](../questions/README.md#a-csv-with-unknown-column-names).

StatementProof reads every CSV itself. The rows of a CSV, and a PDF that has its CSV, never reach a model.

A model only proposes. StatementProof checks every proposal and decides alone whether the statement is right.

## Choose a model

Add one line to the workspace and one table for the model to the [configuration file](../mcp/README.md#set-it-up). Then restart the program.

| `ai` in the workspace | Who is asked | What leaves your network |
| --- | --- | --- |
| Left out | Nobody. The PDF waits for its CSV, and you match unknown columns yourself. | Nothing |
| `"local"` | A model in [Ollama](https://ollama.com/) on your computer or in your home network | Nothing |
| `"cloud"` | The provider under `[ai.cloud]` | The pages with [most words hidden](#what-a-cloud-model-sees), and unknown column names |
| `"cloud_with_full_text"` | The same provider | The full text of the pages, and unknown column names |

### On your computer

```toml
[workspaces.personal]
statements = ["/Users/you/Private/statements"]
outbox = "/Users/you/Private/exports"
state = "/Users/you/Private/statementproof-state"
ai = "local"

[ai.local]
model = "name-of-a-downloaded-model"
```

| Setting | Meaning |
| --- | --- |
| `model` | Name of a model that you downloaded with Ollama. A model that Ollama runs in the cloud is refused. |
| `address` | Where Ollama listens, `http://127.0.0.1:11434` by default. It must be this computer, a private network address, or a name that only exists in a home network, such as `ollama` or `nas.lan`. |

Small models make more mistakes. A mistake that the checks notice does not get into an export, but the statement then waits for you. [Measure a model](#measure-a-model) before you use it.

### In the cloud

Save the API key alone in a file that your assistant cannot read. Then name the file.

```toml
[workspaces.personal]
statements = ["/Users/you/Private/statements"]
outbox = "/Users/you/Private/exports"
state = "/Users/you/Private/statementproof-state"
ai = "cloud"

[ai.cloud]
provider = "anthropic"
model = "claude-opus-5-6"
key_file = "/Users/you/Private/ai-key"
```

| Setting | Meaning |
| --- | --- |
| `provider` | `"anthropic"` or `"openai"` |
| `model` | Name of the model at that provider. It must support structured outputs. |
| `key_file` | Full path of the file with the API key |

The provider bills you for each page and for each new list of column names. StatementProof asks once, and a second time only when the first answer cannot be used.

## What a cloud model sees

Only the text of pages that show an amount is sent, never the PDF itself. With `ai = "cloud"`, StatementProof replaces words before it sends a page.

| On the page | Sent |
| --- | --- |
| Dates and anything in the form of a date, a month or a year beside the rest of its date, and a number of one or two digits that has no other number beside it | As printed |
| Words that every statement uses, such as `Payment`, `Interest` or `Previous balance`, and currency codes | As printed |
| An amount, such as `$84.75` | A code such as `A12`, with a minus sign when it is negative |
| Everything else, such as names, addresses, merchants and account numbers | A code such as `W13` |

StatementProof puts the printed words back on your computer. The provider still learns when you made transactions and how many. A merchant whose name is made of common statement words stays readable.

**For a CSV with unknown columns**, only the column names are sent, with both cloud settings. They are sent as written, because a hidden name would mean nothing. A row, an amount or the file name is never sent. StatementProof takes a line for column names only when it stands right above the first row, and never when one of them holds more than three digits. If your bank prints other text in that exact place, such as your name, the text is sent too.

`ai = "cloud_with_full_text"` sends the pages as they are, with your name, address and merchants. Choose it only if you accept that.

OpenAI is told not to store the request. Every provider can still keep what it receives for a limited time under its own terms. Read them first.

## Measure a model

This command asks a model about nine made-up statements and compares its answers with the right ones.

```sh
statementproof measure-model --config /Users/you/.config/statementproof.toml --ai local
```

It needs the table of the model in the configuration file. It never opens your folders, so no real statement can reach the model. `--ai` takes the same values as the setting of a workspace, and a cloud provider bills you as usual. Every statement is read three times. `--times 1` gives a first impression.

The report has one line for each statement. These are example values.

```text
Reading 1 of 3             Found Missed Added Wrong dates  amounts  directions  texts   Seconds  Result
Two printed dates              6      0     0           0        0           0      0       9.8  right
Payments with a sign           5      1     0           0        0           0      0      10.4  waits: balance_change_differs, pdf_entry_not_read_by_ai
Payments without a sign        5      0     0           0        0           2      0       8.7  WRONG, but passes every check
```

| Column | Meaning |
| --- | --- |
| Found, Missed, Added | Transactions the model read, left out and made up. For a CSV, these are columns. |
| Wrong dates, amounts, directions, texts | Mistakes in the transactions it found |
| Result | `right`, or `waits` with the [reasons](../domain/README.md#review-causes) why such a statement would wait for you. `WRONG, but passes every check` is the worst result: such a mistake would get into an export. |

A model is good enough when it reads every statement right three times in a row. The made-up statements cover one and two printed dates, payments with and without a sign, foreign amounts, several pages, a page without transactions, and Dutch and German column names. Your bank can print something they do not cover, so still look at the first statements a new model reads.

No results of real models are listed here yet. [Issue 29](https://github.com/Lavantech/StatementProof/issues/29) collects them, with the version of the model and the computer.

## What happens to an answer about a PDF

1. Every date, description and amount must be printed on the lines the model names, and a line counts for one transaction only. Otherwise the page is asked about once more, and then the statement waits.
2. StatementProof reads the printed dates and amounts itself. The model never supplies a number.
3. The opening balance and the transactions must add up to the closing balance. The balances, the period and the account come from the PDF without AI, or from you.
4. A transaction that StatementProof finds on the PDF and the model left out blocks the statement. So do transactions that cancel each other out and that StatementProof cannot find.
5. A posting date counts only when the PDF proves it. Otherwise the date is a transaction date, and the setting `missing_posting_dates` decides.

A statement that passes is recorded like any other. If it does not, StatementProof [asks you](../questions/README.md) for what is missing, or says what differs.

These checks cannot find everything. Two errors that cancel each other out leave the total right, such as a purchase and a refund of the same amount with their directions swapped. A description from the line above or below a transaction can also pass. Look at a statement that AI read before you rely on it.

## When something goes wrong

Pages the model already read are kept in the state folder, so an interruption costs only the page that was being read. They are forgotten together with the transactions of the statement.

| What you are told | What you can do |
| --- | --- |
| The model could not be reached or was too busy | Start the model, or wait. Then export again. |
| The model refused to read this file | Check the model name, the address and the key. |
| The model declined to read a page | Choose a model that takes longer texts, or add the CSV. The other files are still read. |
| The answer does not fit the file | Export again, or choose another model. For a CSV, you can also match the columns yourself. |
| The transactions do not add up, or one was left out | Choose another model, then export again. The form offers to let AI [read the PDF again](../questions/README.md#a-pdf-that-ai-read-wrong). |

An answer is kept until you ask for another reading, even when you change the model in between.

A scanned PDF has no text, so it cannot be read. The same is true for a PDF that is not a credit card statement.
