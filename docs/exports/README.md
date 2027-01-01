# Exports

Ask your assistant to export your statements, and name a format if you want, such as "export my statements as XLSX". Without a name, StatementProof writes the formats in the setting [`export_formats`](../settings/README.md#folders-and-exports).

## Where the files go

The first export asks you where to save the files, in a form or in the conversation when your assistant shows no forms. It suggests `~/StatementProof/exports`, and you can type any other folder. StatementProof creates it when it does not exist yet and uses it from then on.

You can also name the folder right away, or choose another one later. You confirm it once.

> Process all the statements in ~/Downloads/statements and save the exports in ~/Documents/budget

Files that were exported before stay where they are, and the assistant tells you the folder when you export the same statements again. To have them in the new folder too, ask the assistant to export everything again. `statementproof folders` shows the folder you chose. A [configuration file](../settings/README.md#folders-and-exports) can set it for good, and then nothing asks.

## Formats

| Format | Use it for |
| --- | --- |
| OFX | Budget and finance programs. It also holds the period and the closing balance. |
| XLSX | Excel, LibreOffice and other spreadsheet programs. Dates and amounts are real dates and numbers. |
| CSV | Programs that import CSV |

## What an export holds

An export holds every transaction that is new or corrected since the last one. Each format remembers its own exports, so the first CSV after months of OFX holds everything.

StatementProof also looks whether the files of the statements you export still exist. When you deleted, moved or renamed them, it writes them again without asking, and the assistant says so. Importing such a file a second time can double its transactions, unless your bank prints transaction IDs and your finance program compares them. So leave imported files in their folder when you keep your statements in one place, or export only the folder with the new ones.

StatementProof never overwrites a file and never invents a transaction ID. The ID is the one that your bank prints in a column such as "Reference number", or it is missing. Every file is read back and compared with the statement before it appears.

CSV and XLSX have the columns `Posting date`, `Transaction date`, `Type`, `Description`, `Category`, `Amount`, `Currency`, `Foreign amount`, `Foreign currency`, `Exchange rate`, `Account ending` and `Transaction ID`. Purchases are negative.

## Types and categories

Every transaction has a type: `Purchase`, `Cash advance`, `Interest`, `Fee`, `Other charge`, `Payment`, `Refund` or `Other credit`. When your statement prints the type, that word counts. Otherwise your assistant chooses it from the description.

A category is only there when your statement prints one, and it is exported exactly as printed. StatementProof never chooses a category. Your finance program does that better, because it knows your other accounts.

- **CSV and XLSX** have a `Type` and a `Category` column.
- **OFX** has its own list of types, without a word for a purchase. A purchase and a refund are `POS`, which stands for point of sale. A cash advance is `CASH`, interest is `INT`, a fee is `FEE` and a payment is `PAYMENT`. Everything else is `OTHER`. The note of the transaction always names the exact type and the category, such as `Purchase | Category Restaurants`.

Many finance programs ignore the type of an OFX transaction but show its note, so you see the exact type there too. Whether you owe more or less always follows from the sign of the amount.

## Purchases in another currency

`Amount` is always what your bank charged. When the statement also prints the foreign amount, its currency or the exchange rate, the export has them exactly as printed. StatementProof never calculates a rate that is not there.

- **CSV and XLSX** have a column for each of the three. They are empty for a purchase in the currency of your card.
- **OFX** has a note that finance programs show with the transaction, such as `Foreign amount 20.00 USD, exchange rate 1.36950`. The file also has the rate in the field that OFX has for it, when the foreign amount times the rate gives the charge.

A statement that an older version recorded is not read again, so it stays without a type, a category and these details.

## Look at the transactions yourself

The assistant only ever gives you counts and dates. To see the transactions, open an XLSX or CSV export, or import the OFX file into your finance app.

## Open a CSV in a spreadsheet program

Prefer XLSX. A spreadsheet program may change long numbers and leading zeros of a CSV when it opens one.

A CSV has no way to say that a text is not a formula. So when a description, a category or an ID starts like one, with `=`, `+`, `-` or `@`, the CSV has a `'` in front of it. XLSX does not need that.
