# Domain vocabulary and contracts

## Implemented today

A **source** is one document. A **statement** groups evidence for an account and period. A **format** is the result of a trusted content detector. A routing plan only selects the next extraction step.

The application port `FormatDetector::detect` takes bytes and returns a `SourceFormat`. It must return `Unknown` for a layout it does not recognize, and it must not do I/O or call a model. `CsvStatementReader` implements it. `SourceFormat` names `Csv`, `Xlsx`, `Pdf` and `Unknown`. Naming a format does not mean a reader exists for it. Only CSV has one, so any group containing an XLSX file goes to review. The caller of `plan_extraction` is responsible for account and period association and exact file deduplication. The function is pure and independent of discovery order.

| Sources after association | Plan |
| --- | --- |
| None | Review missing source |
| Any unrecognized layout or XLSX file | Review unsupported format |
| One CSV | CSV reader |
| One CSV plus one PDF | CSV reader, with PDF evidence |
| One PDF only | PDF route subject to separate privacy authorization |
| More than one CSV, or more than one PDF | Review ambiguous sources |

If an expected CSV changes layout, report the unknown format. Do not silently select PDF or send data to a model. Approval to attempt extraction never establishes verification.

### Financial types

| Type | Guarantee |
| --- | --- |
| `Money` | Whole cents in an integer, tied to a currency. Adding different currencies or overflowing is an error. |
| `Currency` | CAD, USD or AUD, which all have 100 cents to the unit. Any other code is an error. |
| `Date` | A real calendar date without a time or time zone, from the `jiff` library. An impossible date is an error. |
| `EntryDates` | A posting date, a transaction date or both. An entry without any date cannot be created. |
| `Transaction` | The bank's own transaction ID when there is one, the entry's dates, the source description, the bank's own type text when there is one, the source amount and the customer-perspective amount. |

The reader establishes whether purchases are positive or negative in the source. `Transaction` keeps the source amount and derives the customer amount from it, where purchases are negative and payments and refunds are positive. A missing date stays missing and is never filled from the other one. A missing transaction ID stays missing too, and SyncEngine never makes one up. Transactions cannot be compared with `==`, because two genuine purchases can match in every field.

A `Transaction` is not verified. Debug output for `Money` and `Transaction` hides amounts, dates, descriptions and IDs, and error messages never contain them. Exchange rates, evidence and account identity are not modeled yet.

### Reading a statement

The application port `StatementParser::parse` takes bytes and the facts the owner has confirmed so far. It returns one of these.

| Result | Meaning |
| --- | --- |
| `ParsedStatement` | One `ParsedRow` for each line that is not blank after the header, plus the header's line number and the columns that were not used. |
| `NeedsConfirmation` | The file leaves something unclear. The list names each missing fact: the columns, the currency, the date order or the sign. |
| `UnrecognizedLayout` | The document is not a statement this reader understands. |

A `ParsedRow` holds the line number and either a `Transaction` or a `RowProblem`. A problem names the first thing wrong with the row and never contains statement data. The caller must not treat a statement with any `RowProblem` as complete. Only the owner can confirm a fact. An AI assistant cannot.

`CsvStatementReader` knows no bank by name. It works from the file itself.

- **Columns** are found by common names, in any order, separated by commas, semicolons or tabs. A layout needs a date, a description and an amount. The amount may be one signed column, a debit and a credit column, or one column for each currency. Two columns for the same fact make the layout unknown. A column that is not understood is listed as unused.
- **The transaction ID** comes from a column such as `Transaction ID` or `Reference Number`. It is kept as written, even when two rows share it. A column named only `Reference` or `ID` is listed as unused, because it may hold a note or a row number that repeats in other files.
- **Text above the header** is skipped within the first 50 lines. When the first line is already a row, the owner names the columns.
- **Dates** may be written in several ways, always with a real calendar date. `03/02/2026` has two readings, so one clear date such as `03/25/2026` must settle the order for the whole file. Otherwise the owner confirms it.
- **A single date column** named `Date` is the posting date. Beside a posting date, it is the transaction date.
- **The sign** of a single amount column comes from types that always mean money out, such as `Purchase` or `Fee`, or money in, such as `Refund`. They must all agree. When every amount has the same sign, each type must be one of these. `Payment` never settles the sign, because it means money in on a card and money out on a bank account.
- **Amounts** have up to two decimals and may use a dollar sign, comma thousands separators or parentheses. Anything else is a problem.
- **The currency** comes from a currency column or the amount's column name. Otherwise the owner confirms it.
- **Each line is one row**, read on its own, so a damaged row cannot hide the next one. Repeated identical rows are all kept.
- **A type that contradicts the sign** is a problem for that row, even after the owner confirms the sign. Here `Payment` counts as money in.

## Planned financial vocabulary

- **Account** belongs to one workspace. A masked identifier alone may be ambiguous.
- **Transaction** is one posted account entry. Separate transaction date and posting date. Preserve source sign, customer-perspective signed amount, currency, source description, classification and available FX data.
- **Revision** is an immutable interpretation with a reason, origin and supporting evidence. Distinguish generated identifiers from bank-issued ones.
- **Evidence** identifies a document, page or row, the extraction method and the fields it supports. Inferences retain their origin.
- **Economic event** may link a transfer across accounts. The source entries remain independent. Never manufacture a counterpart.
- **Review item** records the unresolved field, competing evidence and its effect on eligibility. Revalidate after human resolution.
- **Export** is a successful selection of eligible transaction revisions. A full, incremental or date-range request refers to an explicit scope and, for incremental exports, a successful baseline.

## Planned interfaces

| Port | Input and guarantee |
| --- | --- |
| StatementSource, BankAdapter | Authorized directory and contents yield document candidates with evidence. Reject unauthorized access or ambiguous association. |
| DocumentReader, AiProvider | XLSX inputs or permitted document chunks yield candidates with provenance. Unsupported or failed reads cannot yield verified records. |
| TransactionNormalizer, VerificationRule | Source fields yield exact normalized values and per-field checks. Preserve unknowns and contradictions. |
| IdentityResolver, CategoryProvider | Evidence yields identities or review items. Optional categories use an approved vocabulary and may remain Unknown. |
| TransactionRepository, CheckpointStore | Workspace-scoped revisions and job progress must be retry-safe. Report durability limits for each mode. |
| ExportWriter, ExportValidator | Eligible revisions yield a candidate OFX artifact. Independently check structure, counts, signs, dates and balances before publishing. |

## Statement reference

Banks disagree on column names, date order and sign. Some write purchases as positive amounts and some as negative. For customer-perspective OFX amounts, purchases are always negative. Preserve source amounts. A paired PDF may provide balances, period, masked identity and FX details. A filename cannot establish the period.

Under the [OFX 2.3 credit card profile](https://financialdataexchange.org/wp-content/uploads/2025/12/OFX-Banking-Specification-v2.3.pdf#page=228), require account identity, currency and a verified ledger balance with its as-of date. Map posting date to DTPOSTED, initiation date to DTUSER when known, and signed amount to TRNAMT. Map the bank's own transaction ID to FITID and never invent one. A transaction without a bank ID is exported without a FITID, although the OFX standard requires one, so strict readers may reject the file. Do not guess a balance or derive a financial date from the filename.

Release only verified required fields or human-confirmed values that pass revalidation. A conflicting optional category can remain unknown. A missing balance or unresolved amount blocks that account's export.
