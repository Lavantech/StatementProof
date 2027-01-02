# How AI reads your statements

Every bank prints its statements differently, so AI has to find the transactions on a page. The AI is the assistant that you already use, such as Claude Code. StatementProof is a tool that it calls. It has no AI of its own, connects to no other service and needs no API key.

You choose the model in your assistant, as always. The better the model, the fewer statements are left for you.

The assistant only points to text on the page. StatementProof reads the balances, the period, the account, the dates and the amounts from the PDF itself, and decides alone whether the statement is right.

1. You ask your assistant to export your statements.
2. StatementProof opens the PDFs and gives the assistant the pages as text, with [names and amounts hidden](#what-the-assistant-sees-of-a-page).
3. The assistant returns the transactions it found. StatementProof puts the printed words back and [checks each one](#what-happens-to-a-reading).
4. StatementProof exports the statements that are proven, and [asks you](../questions/README.md) for what is missing.

## What the assistant sees of a page

Only the text of pages that show an amount, never the PDF itself or its name. StatementProof always replaces words before it shows a page. No setting turns that off.

| On the page | What the assistant gets |
| --- | --- |
| Dates and anything in the form of a date, a month or a year beside the rest of its date, and a number of one or two digits beside the name of a month | As printed |
| Words that every statement uses, such as `Payment`, `Interest` or `Previous balance`, and currency codes | As printed |
| An amount, such as `$84.75` | A code such as `A12`, with a minus sign when it is negative |
| Everything else, such as names, addresses, merchants and account numbers | A code such as `W13` |

StatementProof puts the printed words back on your computer. The company that runs the model still learns when you made transactions and how many. A merchant whose name is made of common statement words stays readable.

The pages become a part of the conversation. Your assistant and its company keep them like everything else you write there.

An assistant that can open files could read a PDF directly, and would then see everything. StatementProof tells it not to, but [cannot prevent it](../../SECURITY.md#answering-an-assistant).

## What happens to a reading

1. Every date, description, category, amount and exchange rate must be printed on the lines the assistant names, and a line counts for one transaction only. Otherwise the assistant is told what is wrong and reads the page again. After three wrong readings the statement waits for you.
2. StatementProof reads the printed dates and amounts itself. The assistant never supplies a number.
3. The opening balance and the transactions must add up to the closing balance. The balances, the period and the account come from the PDF without AI, or from you.
4. A transaction that StatementProof finds on the PDF and the assistant left out blocks the statement. So do transactions that cancel each other out and that StatementProof cannot find. The assistant is told once and reads the PDF again.
5. When the PDF prints no sign and some amounts cancel each other out, the form shows them and asks whether purchases and payments are the right way round.
6. A posting date counts only when the PDF proves it. Otherwise the date is a transaction date, and the setting `missing_posting_dates` decides.

A page that was read right is kept in the state folder, so an interruption costs only the pages that were not read yet. It is not read again unless you ask for it. The readings are forgotten together with the transactions of the statement.

### What the checks cannot prove

One amount that is missing, invented or wrong is found, because the statement no longer adds up. These mistakes can still pass.

- **A wrong description.** The text from the line above or below a transaction can be taken for its description, or a part of it can be missing. The assistant is told about words right beside the description that it left out. After two tries the page is accepted without them.
- **Swapped directions that cancel exactly.** On a PDF that marks no payment with a sign, two purchases that together equal one payment add up either way.
- **A wrong type or a category left out.** A type that the page prints counts more than what the assistant says. When the page prints none, the assistant can take a fee for a purchase. Whether you owe more or less is checked all the same.
- **Foreign details left out.** StatementProof records an amount beside the name of another currency, and the number on a line that names an exchange rate, by itself. When several numbers could be meant, or the currency has an unusual name, they can be missing in the export. The charged amount is still right.
- **Two transactions left out that cancel exactly**, such as a purchase and its refund, when StatementProof cannot recognize their lines on the PDF itself.

Look at the first statements that a new model reads before you rely on them.

## When something goes wrong

| What you are told | What you can do |
| --- | --- |
| The assistant could not read every page | Choose another model in your assistant and export again. The form offers to let it [read the PDF again](../questions/README.md#a-pdf-that-ai-read-wrong). |
| The transactions do not add up, or one was left out | The same |
| The PDF is a scan | Install Tesseract and [compare the result with the paper](../questions/README.md#a-scanned-statement). The assistant gets the recognized text with hidden words, never the picture. |
| The PDF is not a credit card statement | Nothing. StatementProof cannot read another kind of statement. |

## Measure a model

This command lets a model read made-up statements and compares its answers with the right ones. It uses [Claude Code](https://code.claude.com/docs/en/overview) or [Codex](https://developers.openai.com/codex/) with your own sign-in, so your plan or your account there pays for it.

```sh
statementproof measure-model opus
```

`opus` is the name of the model, as in `claude --model opus`. The assistant sees only the made-up statements, in a temporary folder, and no other tool or setting of yours. It never gets a real statement.

| Option | Meaning |
| --- | --- |
| `--assistant codex` | Measures a model of Codex instead of Claude Code |
| `--effort high` | How hard the model thinks, in the words of your assistant |
| `--times 1` | How often every statement is read. Three times by default. |
| `--statements 50` | How many statements the model gets in one conversation. Seven by default. The others are made up by a fixed pattern and share one line of the report. |

The report has one line for each statement. These are example values.

```text
Reading 1 of 3             Found Missed Added Wrong dates  amounts  types  texts  foreign  Result
Two printed dates              6      0     0           0        0      0      0        0  right
Payments with a sign           5      1     0           0        0      0      0        0  waits: pdf_entry_not_read_by_ai, balance_change_differs
Foreign amounts                5      0     0           0        0      0      0        1  WRONG, but passes every check
```

| Column | Meaning |
| --- | --- |
| Found, Missed, Added | Transactions the model read, left out and made up |
| Wrong dates, amounts, types, texts, foreign | Mistakes in the transactions it found. The last one counts wrong or missing foreign amounts, currencies and exchange rates. |
| Result | `right`, or `waits` with the [reasons](../domain/README.md#review-causes) why such a statement would wait for you. `WRONG, but passes every check` is the worst result: such a mistake would get into an export. A statement that only asks for a posting date or which amounts are payments counts as right, because no model can avoid that question. |

A model is good enough when it reads every statement right three times in a row. The made-up statements cover one and two printed dates, payments with and without a sign, foreign amounts, several pages, and a page without transactions. Your bank can print something they do not cover.

### Results

Measured on January 1, 2027, with the seven statements, once at each effort that the assistant offers. The models of Codex read them three more times at the lowest effort.

| Model | Right, of seven | Seconds for all seven |
| --- | --- | --- |
| Claude Opus 5.6 | 7 at every effort | 28 to 54 |
| Claude Sonnet 5.6 | 7 at every effort | 23 to 76 |
| Claude Haiku 5.5 | 7 at every effort | 32 to 113 |
| gpt-6.3-astra | 7 at every effort | 26 to 57 |
| gpt-6.2-astra | 7 at every effort | 22 to 63 |
| gpt-6.1-terra | 7 at every effort | 25 to 49 |
| gpt-6.2-sol | 7 at every effort | 36 to 65 |
| gpt-6.1-sol | 7 at every effort | 30 to 62 |
| gpt-6-astra | 7 at every effort | 38 to 75 |
| gpt-6-sol | 6 or 7 | 48 to 84 |
| gpt-6-luna | 5 to 7 | 64 to 168 |
| gpt-5.6-luna | 1 to 6 | 75 to 254 |

- **More effort mostly costs time.** The models that read everything right did so at the lowest effort too.
- **Six models of Codex are good enough**: gpt-6.3-astra, gpt-6.2-astra, gpt-6.1-terra, gpt-6.2-sol, gpt-6.1-sol and gpt-6-astra. They read everything right three times in a row.
- **Avoid gpt-6-luna and gpt-5.6-luna.** Only these two made mistakes that pass every check in the first reading.
- **Many statements at once.** gpt-6.2-astra read 2,000 statements in one conversation without a mistake, in 72 seconds, and gpt-6.3-astra read 1,000 in 73 seconds. gpt-6.1-terra is right with 50 statements and gives up at 200.
