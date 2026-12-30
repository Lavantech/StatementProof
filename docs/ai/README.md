# Using AI

Every bank prints its statements differently, so an AI model reads the transactions from your PDFs. You choose which one. Until you do, nothing is sent anywhere and no statement can be exported.

A model only proposes. StatementProof reads the balances, the period and the account from the PDF itself, checks every proposal against the page, and decides alone whether the statement is right.

## Choose a model

Name the model when you run [`statementproof setup`](../setup/README.md#choose-a-model) for the first time. Later, add one line to the workspace and one table for the model to the [configuration file](../settings/README.md), and restart the program.

| `ai` in the workspace | Who is asked | What leaves your network |
| --- | --- | --- |
| Left out | Nobody. Every new statement waits as `ai_needed`. | Nothing |
| `"local"` | A model in [Ollama](https://ollama.com/) on your computer or in your home network | Nothing |
| `"cloud"` | The provider under `[ai.cloud]` | The pages with [names and amounts hidden](#what-a-cloud-model-sees) |
| `"cloud_with_full_text"` | The same provider | The full text of the pages |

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

The provider bills you for each page that shows an amount. StatementProof asks once, and a second time only when the first answer cannot be used. A page that was read is never sent again, unless you ask for another reading.

## What a cloud model sees

Only the text of pages that show an amount is sent, never the PDF itself. With `ai = "cloud"`, StatementProof replaces words before it sends a page.

| On the page | Sent |
| --- | --- |
| Dates and anything in the form of a date, a month or a year beside the rest of its date, and a number of one or two digits that has no other number beside it | As printed |
| Words that every statement uses, such as `Payment`, `Interest` or `Previous balance`, and currency codes | As printed |
| An amount, such as `$84.75` | A code such as `A12`, with a minus sign when it is negative |
| Everything else, such as names, addresses, merchants and account numbers | A code such as `W13` |

StatementProof puts the printed words back on your computer. The provider still learns when you made transactions and how many. A merchant whose name is made of common statement words stays readable.

`ai = "cloud_with_full_text"` sends the pages as they are, with your name, address and merchants. Choose it only if you accept that.

OpenAI is told not to store the request. Every provider can still keep what it receives for a limited time under its own terms. Read them first.

## Measure a model

This command asks a model about seven made-up statements and compares its answers with the right ones.

```sh
statementproof measure-model --ai local
```

It needs the table of the model in the configuration file. It never opens your folders, so no real statement can reach the model. `--ai` takes the same values as the setting of a workspace, and a cloud provider bills you as usual. Every statement is read three times. `--times 1` gives a first impression.

The report has one line for each statement. These are example values.

```text
Reading 1 of 3             Found Missed Added Wrong dates  amounts  directions  texts   Seconds  Result
Two printed dates              6      0     0           0        0           0      0       9.8  right
Payments with a sign           5      1     0           0        0           0      0      10.4  waits: balance_change_differs, pdf_entry_not_read_by_ai
Foreign amounts                4      0     0           0        0           0      1       8.7  WRONG, but passes every check
```

| Column | Meaning |
| --- | --- |
| Found, Missed, Added | Transactions the model read, left out and made up |
| Wrong dates, amounts, directions, texts | Mistakes in the transactions it found |
| Result | `right`, or `waits` with the [reasons](../domain/README.md#review-causes) why such a statement would wait for you. `WRONG, but passes every check` is the worst result: such a mistake would get into an export. A statement that only asks which amounts are payments counts as right, because no model can avoid that question. |

A model is good enough when it reads every statement right three times in a row. The made-up statements cover one and two printed dates, payments with and without a sign, foreign amounts, several pages, and a page without transactions. Your bank can print something they do not cover, so still look at the first statements a new model reads.

No results of real models are listed here yet. [Issue 29](https://github.com/Lavantech/StatementProof/issues/29) collects them, with the version of the model and the computer.

## What happens to an answer

1. Every date, description and amount must be printed on the lines the model names, and a line counts for one transaction only. Otherwise the page is asked about once more, and then the statement waits.
2. StatementProof reads the printed dates and amounts itself. The model never supplies a number.
3. The opening balance and the transactions must add up to the closing balance. The balances, the period and the account come from the PDF without AI, or from you.
4. A transaction that StatementProof finds on the PDF and the model left out blocks the statement. So do transactions that cancel each other out and that StatementProof cannot find.
5. When the PDF prints no sign and some amounts cancel each other out, the form shows them and asks whether purchases and payments are the right way round.
6. A posting date counts only when the PDF proves it. Otherwise the date is a transaction date, and the setting `missing_posting_dates` decides.

A statement that passes is recorded like any other. If it does not, StatementProof [asks you](../questions/README.md) for what is missing, or says what differs.

### What the checks cannot prove

One amount that is missing, invented or wrong is found, because the statement no longer adds up. These mistakes can still pass.

- **A wrong description.** The text from the line above or below a transaction can be taken for its description, or a part of it can be missing.
- **Swapped directions that cancel exactly.** On a PDF that marks no payment with a sign, two purchases that together equal one payment add up either way.
- **Two transactions left out that cancel exactly**, such as a purchase and its refund, when StatementProof cannot recognize their lines on the PDF itself.

Look at the first statements that a new model reads before you rely on them.

## When something goes wrong

Pages the model already read are kept in the state folder, so an interruption costs only the page that was being read. They are forgotten together with the transactions of the statement.

| What you are told | What you can do |
| --- | --- |
| The model could not be reached or was too busy | Start the model, or wait. Then export again. |
| The model refused to read this file | Check the model name, the address and the key. |
| The model declined to read a page | Choose a model that takes longer texts. The other files are still read. |
| The answer does not fit the file | Export again, or choose another model. |
| The transactions do not add up, or one was left out | Choose another model, then export again. The form offers to let AI [read the PDF again](../questions/README.md#a-pdf-that-ai-read-wrong). |

An answer is kept until you ask for another reading, even when you change the model in between.

A scanned PDF has no text, so it cannot be read. The same is true for a PDF that is not a credit card statement.
