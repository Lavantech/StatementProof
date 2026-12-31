# Exports

Ask your assistant to export your statements, and name a format if you want, such as "export my statements as XLSX". Without a name, StatementProof writes the formats in the setting [`export_formats`](../settings/README.md#folders-and-exports). The files appear in your export folder.

| Format | Use it for |
| --- | --- |
| OFX | Budget and finance programs. It also holds the period and the closing balance. |
| XLSX | Excel, LibreOffice and other spreadsheet programs. Dates and amounts are real dates and numbers. |
| CSV | Programs that import CSV |

## What an export holds

An export holds every transaction that is new or corrected since the last one. Each format remembers its own exports, so the first CSV after months of OFX holds everything. If you lost your files, ask the assistant to export everything again.

StatementProof never overwrites a file and never invents a transaction ID. The ID is the one that your bank prints in a column such as "Reference number", or it is missing. Every file is read back and compared with the statement before it appears.

CSV and XLSX have the columns `Posting date`, `Transaction date`, `Description`, `Amount`, `Currency`, `Foreign amount`, `Foreign currency`, `Exchange rate`, `Account ending` and `Transaction ID`. Purchases are negative.

## Purchases in another currency

`Amount` is always what your bank charged. When the statement also prints the foreign amount, its currency or the exchange rate, the export has them exactly as printed. StatementProof never calculates a rate that is not there.

- **CSV and XLSX** have a column for each of the three. They are empty for a purchase in the currency of your card.
- **OFX** has a note that finance programs show with the transaction, such as `Foreign amount 20.00 USD, exchange rate 1.36950`. The file also has the rate in the field that OFX has for it, when the foreign amount times the rate gives the charge.

A statement that is already recorded is not read again, so it stays without these details.

## Look at the transactions yourself

The assistant only ever gives you counts and dates. To see the transactions, open an XLSX or CSV export, or import the OFX file into your finance app.

## Open a CSV in a spreadsheet program

Prefer XLSX. A spreadsheet program may change long numbers and leading zeros of a CSV when it opens one.

A CSV has no way to say that a text is not a formula. So when a description or an ID starts like one, with `=`, `+`, `-` or `@`, the CSV has a `'` in front of it. XLSX does not need that.
