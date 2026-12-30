# Domain vocabulary and contracts

## Implemented today

A **source** is one document. A **statement** groups evidence for an account and period. A **format** is the result of a trusted content detector. A routing plan only selects the next extraction step.

The application port `FormatDetector::detect` takes bytes and returns a `SourceFormat`. It must return `Unknown` for a layout it does not recognize, and it must not do I/O or call a model. `CsvStatementReader` and `PdfStatementReader` implement it. `SourceFormat` names `Csv`, `Xlsx`, `Pdf` and `Unknown`. Naming a format does not mean a reader exists for it. XLSX has none, so any group containing an XLSX file goes to review. File intake associates the files and removes exact copies before it calls `plan_extraction`. The function is pure and independent of discovery order.

| Sources after association | Plan |
| --- | --- |
| None | Review missing source |
| Any unrecognized layout or XLSX file | Review unsupported format |
| One CSV | CSV reader |
| One CSV plus one PDF | CSV reader, with PDF evidence |
| One PDF only | PDF route subject to separate privacy authorization |
| More than one CSV, or more than one PDF | Review ambiguous sources |

If an expected CSV changes layout, report the unknown format. Do not silently select PDF or send data to a model. File intake adds two review reasons for this, listed [below](#taking-in-files). Approval to attempt extraction never establishes verification.

### Taking in files

The application port `StatementSource` lists the statement files of one workspace and reads one of them. `WorkspaceFolders` implements it for local folders, and `Workspaces` holds one for each workspace. [Security](../../SECURITY.md#opening-files) describes what is refused.

`take_in_statements` takes a source, the readers and the facts the owner has confirmed for each file. It returns a `StatementIntake`.

| Field | Meaning |
| --- | --- |
| `groups` | Files that belong together, each with its plan and what the readers found. |
| `duplicates` | Files with the same SHA-256 fingerprint as an earlier one. They are not read further. |
| `refused` | Files that could not be opened, with the reason. |
| `other_files` | How many files were left alone because they are hidden or not named as statements. |

`match_statements` decides what belongs together. It never sees a file name.

- **A CSV and a PDF match** when more than half of the CSV rows in the PDF's period and more than half of the PDF entries are the same transactions, with the same date and amount. They do not have to agree fully. The comparison below reports what differs, so a contradiction never looks like a missing PDF.
- **A CSV over several statements** matches each of their PDFs, as long as no two periods share a day. It appears in one group for each PDF.
- **Any other set of several matches** forms one group, which goes to review.
- **A smaller overlap** goes to review when neither file has a better match. So does a PDF without clear dates or without readable entries that may cover the same dates. One purchase that two cards happen to share does not disturb two clear pairs.
- **A CSV without a match** is planned alone, without PDF evidence.
- **A PDF without a match** is planned as PDF only, unless a file that could not be read holds more than half of the PDF's amounts. That file is probably its CSV, so the PDF goes to review as `PossibleCsvNotRead`. When the PDF has no readable entries, any unread file with amounts holds it back. A file that could not be opened, or an XLSX file, holds nothing back.
- **A CSV that needs a confirmed fact, and a PDF the reader refused,** go to review as `UnreadableSource`. A scanned PDF is one of these.

A CSV that covers half of a PDF or less goes to review.

### Financial types

| Type | Guarantee |
| --- | --- |
| `Money` | Whole cents in an integer, tied to a currency. Adding different currencies or overflowing is an error. |
| `Currency` | CAD, USD or AUD, which all have 100 cents to the unit. Any other code is an error. |
| `Date` | A real calendar date without a time or time zone, from the `jiff` library. An impossible date is an error. |
| `EntryDates` | A posting date, a transaction date or both. An entry without any date cannot be created. |
| `StatementPeriod` | A first and a last day, never in the wrong order. |
| `MaskedAccount` | The last four digits of an account number. The rest is dropped as soon as it is read. |
| `AmountOwed` | A statement balance in whole cents. Positive means the customer owes the bank. |
| `Transaction` | The bank's own transaction ID when there is one, the entry's dates, the source description, the bank's own type text when there is one, the source amount and the customer-perspective amount. |

The reader establishes whether purchases are positive or negative in the source. `Transaction` keeps the source amount and derives the customer amount from it, where purchases are negative and payments and refunds are positive. A missing date stays missing and is never filled from the other one. A missing transaction ID stays missing too, and StatementProof never makes one up. Transactions cannot be compared with `==`, because two genuine purchases can match in every field.

A `Transaction` is not verified. Debug output for these types and for PDF evidence hides amounts, dates, descriptions, account digits and IDs, and error messages never contain them. Exchange rates are not modeled yet.

### Reading a statement

The application port `StatementParser::parse` takes bytes and the facts the owner has confirmed so far. It returns one of these.

| Result | Meaning |
| --- | --- |
| `ParsedStatement` | One `ParsedRow` for each line that is not blank after the header, plus the header's line number and the columns that were not used. |
| `NeedsConfirmation` | The file leaves something unclear. The list names each missing fact: the columns, the currency or the date order. |
| `DirectionUnknown` | Everything is clear except whether purchases are positive or negative. The caller asks for each reading. |
| `UnknownColumns` | The file has a header, and its names do not settle every column a statement needs. It lists each name with an example from the first row, the field StatementProof knows it as, and what is still missing. |
| `UnrecognizedLayout` | The document is not a statement this reader understands. |

A `ParsedRow` holds the line number and either a `Transaction` or a `RowProblem`. A problem names the first thing wrong with the row and never contains statement data. The caller must not treat a statement with any `RowProblem` as complete. Only the owner can confirm a fact. An AI assistant cannot.

`CsvStatementReader` knows no bank by name. It works from the file itself.

- **Columns** are found by common English and French names, in any order, separated by commas, semicolons or tabs. Upper case and accents make no difference. A layout needs a date, a description and an amount. The amount may be one signed column, a debit and a credit column, or one column for each currency. Two columns for the same fact leave the owner to choose. A column that is not understood is listed as unused. A name with two meanings, such as `Date d'opération`, is never guessed: a statement can use it for the day of the purchase or for the day of the posting.
- **The transaction ID** comes from a column such as `Transaction ID` or `Reference Number`. It is kept as written, even when two rows share it. A column named only `Reference` or `ID` is listed as unused, because it may hold a note or a row number that repeats in other files.
- **Unknown names** are reported when a line of at least three names stands right above a row with a date and an amount. A name has a letter, at most three digits and at most 60 characters, so a line with a card number is never taken for a header. When two lines could be the header, none is used. The owner then [matches the columns](#matching-unknown-columns).
- **Text above the header** is skipped within the first 50 lines. When the first line is already a row, the owner names the columns.
- **Dates** may be written in several ways, always with a real calendar date. `03/02/2026` has two readings, so one clear date such as `03/25/2026` must settle the order for the whole file. Otherwise the owner confirms it.
- **A single date column** named `Date` is the posting date. Beside a posting date, it is the transaction date. A row that was posted before it was made is a problem.
- **The sign** of a single amount column comes from types that always mean money out, such as `Purchase` or `Fee`, or money in, such as `Refund`. They must all agree. When every amount has the same sign, each type must be one of these. `Payment` never settles the sign, because it means money in on a card and money out on a bank account. When the file does not settle it, file intake reads it both ways and [the balances decide](#which-way-round-the-amounts-are).
- **Amounts** have up to two decimals and may use a dollar sign or parentheses. They are written as `1,234.56` or the French way, as `1 234,56`. A comma before three digits always separates thousands, so `1,234` is 1234.00. Anything else is a problem.
- **The currency** comes from a currency column or the amount's column name. When both name one, they must agree. Otherwise the owner confirms it.
- **Each line is one row**, read on its own, so a damaged row cannot hide the next one. Repeated identical rows are all kept.
- **A type that contradicts the sign** is a problem for that row, even after the owner confirms the sign. Here `Payment` counts as money in.

### Matching unknown columns

A match says which `StatementField` each column of the header holds, or that it holds none. The fields are the transaction ID, transaction date, posting date, description, type, amount, debit, credit and currency. Only a match that the owner confirmed is used. It is kept with the exact header names, so the reader refuses it for any other header, and it never reads the header as a transaction. Dates and amounts always come from the rows. A file that is read this way passes the same checks as any other CSV.

`assess_group` suggests a match for the owner to check. It comes from the first of these that exists.

1. The latest match the owner confirmed for another file with exactly the same names. It is suggested as it is, and nothing is added to it.
2. A match from the application port `ColumnMatcher`, which `ColumnNameReader` in `statementproof-ai-reading` implements. It gets the names and nothing else. An answer that uses a field twice, or names a column that does not exist, is asked for once more and then refused. A model cannot propose a transaction ID, because a wrong one would make an importer drop transactions.
3. The names StatementProof knows. They also fill the columns that the model leaves open.

`ColumnMatchStore` keeps what a model proposed for each list of names, so the same header is asked about once. `take_back_csv_answers` forgets the owner's answers about a CSV as long as its statement still waits.

### Reading evidence from a PDF

The application port `EvidenceReader::read_evidence` takes the bytes of a PDF and returns `StatementEvidence` or an `EvidenceProblem`, which says why the file was refused. Each fact is one of these.

| Evidence | Meaning |
| --- | --- |
| `Found` | One value, with the page it came from. |
| `NotFound` | The PDF does not state it in a form the reader understands. |
| `Conflicting` | The PDF states different values. Each one is listed with its page, and no value is chosen. |
| `Confirmed` | The PDF leaves a gap, and the owner filled it. The reader never returns this. |

`PdfStatementReader` knows no bank by name. It places words by their position on the page and works from common labels. It uses no AI. It also returns the text of every page that shows an amount, for [a PDF without a CSV](#a-pdf-without-a-csv).

- **Balances** follow a label such as `Previous balance` or `New balance`, beside it or below it. A balance in the customer's favour is negative. An amount without cents is not read.
- **The period** follows a label such as `Statement period`, or stands alone as a range of two dates. A numeric period that reads as two different ranges is conflicting.
- **The balance date** is the date printed with the closing balance, and otherwise the last day of the period.
- **The account** follows an account label. Without one, a card label or a masked number is used. A long number without a label or a mask is ignored.
- **The currency** comes from a balance or the heading of the amount column. A PDF often leaves it out, which is not a problem.
- **Entries** are lines that start with one or two dates and end with an amount. A date without a year takes it from the period.
- **Only credit card statements are read.** The PDF must mention a minimum payment, a credit limit or available credit.

[Security](../../SECURITY.md#reading-a-pdf) lists the limits on size and work.

### Comparing a CSV with its PDF

`reconcile` takes a `ParsedStatement` and the `StatementEvidence` of its PDF. It returns a `Reconciliation` with a list of `Finding`s and the lines of the rows this PDF does not cover. No findings means that the PDF and the rows it covers agree. It changes nothing in either source and never picks a side.

| Finding | Meaning |
| --- | --- |
| `NotFound`, `Conflicting` | A fact that export needs is missing from the PDF or contradicts itself. A missing currency is allowed. |
| `UnreadRow` | A CSV row could not be read, so the statement is incomplete. |
| `RowNotOnStatement`, `EntryNotInRows` | A row and an entry have no partner with the same amount and dates. This also covers different counts. |
| `BalanceDateOutsidePeriod` | The balance date falls outside the period. |
| `CurrencyDiffers` | A covered row uses another currency than the PDF, or than the first covered row when the PDF names none. |
| `BalanceChangeDiffers` | The opening balance plus every covered row does not give the closing balance. |
| `NoRowInPeriod` | The CSV has rows, and the period the owner wrote covers none of them. Only a CSV without a PDF can have this. |

Many banks let the owner pick any dates for a CSV, so it may cover more than its PDF. A row outside the PDF's period is not a mismatch. It is listed in `rows_not_covered`, and this PDF never verifies it.

- **A row with a posting date** is covered when that date is in the period.
- **A row with only a transaction date** may be posted some days later. Before the period, or in its last 7 days, it is covered only when the PDF has its entry. Earlier in the period it must be in the PDF.
- **A row that could not be read** stays a finding, because its date is unknown.
- **Without one clear period** every row counts as covered.

Banks print charges as positive or negative amounts, and a single date may be the transaction date or the posting date. The comparison tries each reading for the whole statement and keeps the one with the fewest differences. When a PDF prints no negative amount at all, amounts are compared without their sign and the balance check settles the direction. Descriptions are not compared, because banks shorten them differently.

When a PDF prints two dates for a transaction, the earlier one is the transaction date and the later one is the posting date. A posting date in the CSV that matches only the earlier one is listed in `unproven_posting_dates`. It then counts as a transaction date.

`left_out` lists what no statement holds. It names every file that could not be opened, and every readable CSV row that none of the planned statements covers. The owner gets the names of the files in a form, and the assistant gets counts and days.

No findings only means the two documents agree. An export needs a little more, as described next.

### Exporting a statement

`VerifiedStatement::verify` runs the comparison itself and returns either a `VerifiedStatement` or every reason why there is none. Only the same checks without a PDF, described [below](#decisions-of-the-owner), can also create one, so a writer never receives unverified data.

| Blocker | Meaning |
| --- | --- |
| `Disagreement` | The comparison has a finding. This includes a missing account, period, balance or balance date. |
| `CurrencyNotStated` | The PDF names no currency and there is no readable row to take it from. |
| `PostingDateMissing` | A row has only a transaction date, or its posting date is not proven. |

- **Rows the PDF does not cover** are left out.
- **A missing posting date** blocks the export until the owner agrees to use transaction dates as posting dates. The setting applies to the whole workspace and is off by default.
- **Descriptions** keep their first 255 characters. A control character becomes a space, because XML cannot hold it.

### Which way round the amounts are

A CSV often does not say whether a purchase is a positive or a negative number. File intake then keeps both readings, and `assess_group` verifies each of them. The opening balance and the transactions give the closing balance in only one, and that one is used. Nobody is asked.

The balances do not prove the direction in two cases.

- **Both readings add up**, because the two balances are equal.
- **The owner typed a balance, and the reading that adds up has no more purchases than payments.** Two balances typed in the wrong order would look exactly like this.

The statement then waits as `direction_unproven` until the owner says how the CSV writes a purchase.

### Decisions of the owner

An `OwnerDecision` belongs to the exact set of files it was taken for, by their fingerprints, and has a revision. It holds facts about the CSV, such as the order of day and month, and facts about the statement, such as a balance. `ConfirmedStatement::fill_gaps` puts a fact where the PDF has `NotFound` or `Conflicting`. It never replaces a `Found` value. When the PDF shows several account numbers, only one of them is accepted.

Three questions cannot be settled by a check, so the owner answers them with a `Confirmation`.

| Confirmation | Needed when |
| --- | --- |
| `Direction` | The owner said which column or sign means a purchase, and the balances [do not prove it](#which-way-round-the-amounts-are). |
| `NoBankIds` | The bank gave one transaction ID to several transactions. The statement is then exported without IDs. |
| `AnotherAccount` | The same CSV was recorded under another account number for some of the same days. |

A new answer about the CSV takes back a confirmed direction.

`decide` accepts a decision only when all of these hold.

- It is the next revision. Two decisions on the same revision never both count.
- It answers something new.
- The files are still the same.
- With the answer, the statement passes `VerifiedStatement::verify`, or the CSV can be read. An answer about a CSV is also kept while other questions about that file are open.

A CSV without a PDF goes through `VerifiedStatement::verify_without_pdf` once the owner has confirmed its facts. The confirmed period decides which rows count. A row without a posting date counts when its transaction date is in the period. The opening balance and those rows must give the closing balance, as with a PDF.

`run_job` applies the latest decision and verifies the statement again, so a saved decision is never proof by itself. The application port `DecisionStore` describes the storage, and the database refuses to change a saved decision.

### A PDF without a CSV

A PDF alone has no trusted rows, so its transactions are proposals until they pass every check. Three application ports divide the work.

| Port | Task |
| --- | --- |
| `TransactionProposer` | Takes one `PrintedPage` and returns `ProposedTransaction`s, or an `AiProblem`. `PageReader` implements it with any `LanguageModel`. |
| `ProposalStore` | Keeps the proposals of each page, so no page is read twice. |
| `ProposalReader` | Turns proposals into rows. `PdfStatementReader` implements it with the same code that reads dates and amounts elsewhere on the PDF. |

A `ProposedTransaction` holds text as printed, the lines it is printed on, and whether it increases or reduces the debt. It holds no number and no parsed date.

- **A page is accepted** when every text is printed on the named lines. No line belongs to two transactions. The description stands on or beside a line with the date or the amount. Two dates need two places on the page, and a separate sign such as `CR` may not be left out. After two unusable answers the statement goes to review.
- **Amounts** take their value from the print and their meaning from the direction. A printed minus or `CR` on something that increases the debt makes the row unreadable.
- **Dates** without a year take it from the period. When the order of day and month is not certain, the order that makes more rows readable is used. If both read the same number of rows, the rows whose dates differ are unreadable. A posting date outside the period is unreadable too.
- **A posting date** that only the model names does not count. The page has to print it beside a transaction date, or `PdfStatementReader` has to find it. Otherwise it is a transaction date.
- **`VerifiedStatement::verify_proposals`** then needs the same facts and balances as a CSV with a PDF. Every row counts. An entry that `PdfStatementReader` found and no row matches is a finding. Rows that match no entry and cancel each other out are findings as well, because the balances cannot prove them.
- **A recorded statement** with the same balances is unchanged, so its PDF is not sent to a model when the CSV is gone.
- **The bank's transaction IDs** are not taken from a PDF, so these transactions have none.

`run_job` asks the proposer only about pages without kept proposals. After an outage or a refused key or model it asks no more in that job, and every other file that needs AI gets the same cause. A model that declines one page does not stop the next file. `discard_wrong_reading` forgets the kept proposals of a statement that needs review, so that the next job reads it again.

### Remembering statements

A statement is identified by its account digits, currency and period. `compare_with_history` decides what a verified statement means next to the recorded ones.

| Result | When |
| --- | --- |
| `New` | No recorded statement of this account and currency shares a day with it. Two statements may meet on one day when the closing balance of one is the opening balance of the other. |
| `Unchanged` | The same statement with the same transactions, in any order. Nothing is written. |
| `Corrected` | The same statement, every transaction has one recorded partner, and something differs. This becomes the next revision. |
| `Conflict` | It shares other days with a recorded statement, its transactions cannot all be paired, or its details were forgotten. It goes to review. |

A CSV that overlaps another CSV never creates a duplicate, because rows only count through the period of a PDF or of the owner's answer.

Transactions are paired by a bank ID that is unique on both sides, then by equal content, then by a posting date and amount that is unique on both sides. Two purchases of one amount on one day with changed names are not guessed apart. Two different bank IDs are never paired. A bank ID counts only while the transaction still resembles the recorded one. When its date, amount and description all differ, or another recorded transaction is closer, the ID has moved, for example because the bank numbers its rows anew for each file. The statement then goes to review. An ID that the bank gave to two transactions of an account goes to review too, because a finance app would skip one of them. A correction can add a bank ID or a transaction date, and never loses one that was recorded.

The application ports `StatementHistory` and `JobStore` describe the storage, and `WorkspaceStore` implements both with SQLite. The database itself refuses to change a recorded revision. A stored statement is read back through `VerifiedStatement::from_record`, which checks that it still adds up.

### Statements that do not follow each other

`find_gaps` compares the recorded statements of each account and currency in the order of their periods. A `StatementGap` holds two consecutive statements whose balances do not meet, and the days between their periods if there are any.

| Balances | Days between the periods | Result |
| --- | --- | --- |
| Meet | Any | No gap |
| Do not meet | Some | A statement for these days is probably missing. |
| Do not meet | None | The two statements contradict each other. |

A gap never blocks an export. It is computed from what is recorded each time, so it disappears when the missing statement is recorded. A statement whose transactions were forgotten still counts, because its balances are kept.

### Running a job

`start_job` saves the list of statement groups as a job with a random ID. `run_job` processes every unfinished one and reports progress after each. A blocked statement goes to review and the next one continues. Each outcome is `Recorded`, `Unchanged`, `Corrected` or `NeedsReview` with a set of `ReviewCause`s. A cause has a stable code, such as `closing_balance_not_found`, and never contains statement data.

### Review causes

| Code | Why the statement waits |
| --- | --- |
| `source_missing` | There is nothing to read. |
| `source_format_unsupported` | StatementProof cannot read this file format yet. |
| `sources_ambiguous` | Several files may belong together, and their transactions do not settle which. |
| `source_unreadable` | A file is damaged, scanned or protected, a CSV has more than 200,000 lines or 200 columns, or it needs a fact from the owner, such as the order of day and month. |
| `columns_unknown` | The CSV names its columns in a way StatementProof does not know, and the owner has not matched them yet. |
| `csv_possibly_not_read` | Another file could not be read. It holds most of the amounts of this PDF, so it may be its CSV. |
| `sources_changed` | The files changed after the job started, or this export could not process them any more. The next job reads them again. |
| `pdf_missing` | A CSV has no PDF to check it, and the owner has not copied the values yet. |
| `ai_needed` | A PDF has no CSV. Only AI can read its transactions, and the workspace has not chosen a model. |
| `ai_reading_unfinished` | AI has not read every page of the PDF, or has not proposed a match for the columns of the CSV yet. |
| `ai_unavailable` | The model could not be reached, was too busy or took too long. Pages it already read are kept. |
| `ai_refused` | The service refused to answer at all, for example because of a wrong key or an unknown model name. |
| `ai_declined` | The model declined this question, for example because a page is too long for it. |
| `ai_answer_unusable` | The model answered twice with something that is not in the file, or that is not in the required form. |
| `ai_row_unread` | The date or the amount of a transaction read by AI is not clear, or its sign contradicts what AI says it is. |
| `ai_row_not_on_pdf` | AI read transactions that cancel each other out, and StatementProof cannot find them on the PDF. |
| `pdf_entry_not_read_by_ai` | StatementProof sees a transaction on the PDF that AI left out. |
| `account_not_found`, `period_not_found`, `opening_balance_not_found`, `closing_balance_not_found`, `balance_date_not_found`, `currency_not_found` | The PDF does not state this in a form StatementProof recognizes. |
| `account_conflicting`, `period_conflicting`, `opening_balance_conflicting`, `closing_balance_conflicting`, `balance_date_conflicting`, `currency_conflicting` | The PDF states this more than once, with different values. |
| `balance_date_outside_period` | The balance date is not in the statement period. |
| `currency_differs` | The CSV and the PDF name different currencies. |
| `csv_row_unread` | A CSV row could not be read as a transaction. |
| `csv_row_not_on_pdf` | The CSV has a transaction that the PDF does not show. |
| `pdf_entry_not_in_csv` | The PDF shows a transaction that the CSV does not have. |
| `no_row_in_period` | The CSV has rows, and none is in the period the owner wrote. |
| `balance_change_differs` | The transactions do not add up to the change between the two balances. |
| `direction_unproven` | The balances do not prove which amounts are purchases and which are payments. |
| `posting_date_missing` | A transaction has no posting date, or the PDF does not prove the one it has. OFX needs one. |
| `bank_ids_repeat` | The bank gave the same transaction ID to different transactions. |
| `recorded_for_another_account` | The same CSV was recorded before under another account number, for some of the same days. |
| `overlaps_another_statement` | The period shares days with another recorded statement of the account. |
| `differs_from_recorded` | The statement was recorded before, and its changed transactions cannot all be paired with the recorded ones. |
| `details_forgotten` | The transactions of the recorded statement were forgotten, so a change cannot be compared. |

### Exporting recorded statements

`export_statements` exports each recorded statement as one file for each chosen `ExportFormat`: OFX, CSV or XLSX.

| Scope | Contents |
| --- | --- |
| `NewAndCorrected` | Only transactions whose current revision was never exported in this format. A statement without any is skipped. |
| `Everything` | Every transaction of every statement. |

For each statement and format it writes the file, reads it back through `ExportReader`, compares every field with the verified statement, hands the file to the `Outbox` and records the export with its format. The first problem stops that file, and the next one continues. An interruption between publishing and recording is harmless, because the same export gives the same file.

An incremental OFX file still states the full statement's period and closing balance. A corrected transaction with a bank ID keeps the same FITID. A budget program may then update the text and keep the old amount, so the owner has to check a corrected amount there.

`OfxWriter` writes OFX 2.1.1 for one credit card statement.

| OFX field | Value |
| --- | --- |
| `ACCTID` | `XXXX` and the last four digits. The full number is never known. |
| `DTPOSTED`, `DTUSER` | The posting date, and the transaction date when there is one. Every time is noon UTC, so no time zone from UTC-12 to UTC+11 moves the day. |
| `TRNAMT`, `TRNTYPE` | Purchases are negative with `DEBIT`. Payments and refunds are positive with `CREDIT`. |
| `FITID` | The bank's own transaction ID. It is left out when there is none. |
| `NAME`, `MEMO` | The description. OFX allows 32 characters in a name, so a longer one is shortened there and kept whole in the memo. |
| `LEDGERBAL` | The closing balance, negative when the customer owes money, with its date. |
| `DTSERVER` | The balance date, not the current time, so the same statement always gives the same file. |

`CsvWriter` and `XlsxWriter` write one row for each transaction, with the same columns.

| Column | Value |
| --- | --- |
| `Posting date`, `Transaction date` | `2026-12-14` in CSV, a date cell in XLSX. The transaction date is empty when there is none. |
| `Description` | Whole, at any length the format can hold |
| `Amount` | As `TRNAMT` in OFX. A number cell in XLSX. |
| `Currency`, `Account ending` | The currency code and the last four digits, as text |
| `Transaction ID` | The bank's own ID as text, or empty |

A CSV cell cannot be marked as text. `CsvWriter` puts `'` before a description or an ID that starts with `=`, `+`, `-` or `@`, and `CsvReader` takes it away again before the comparison. It does the same after a semicolon, a tab and a line break, where some spreadsheet programs start a new cell. An XLSX file names the balance date as its creation date, so the same statement always gives the same file.

The outbox adds the start of the file's SHA-256 fingerprint to its name, as in `card-1234-2026-12-14-139eeb3b.ofx`. The same export repeated is one file, and a different one gets a new name. A foreign amount and its exchange rate are not exported.

## Planned financial vocabulary

- **Account** belongs to one workspace. A masked identifier alone may be ambiguous.
- **Transaction** is one posted account entry. Separate transaction date and posting date. Preserve source sign, customer-perspective signed amount, currency, source description, classification and available FX data.
- **Revision** is an immutable interpretation with a reason, origin and supporting evidence. Distinguish generated identifiers from bank-issued ones.
- **Evidence** identifies a document, page or row, the extraction method and the fields it supports. Inferences retain their origin.
- **Economic event** may link a transfer across accounts. The source entries remain independent. Never manufacture a counterpart.
- **Review item** records the unresolved field, competing evidence and its effect on eligibility. Revalidate after human resolution.

## Planned interfaces

| Port | Input and guarantee |
| --- | --- |
| DocumentReader | XLSX inputs yield candidates with provenance. Unsupported or failed reads cannot yield verified records. |
| TransactionNormalizer, VerificationRule | Source fields yield exact normalized values and per-field checks. Preserve unknowns and contradictions. |
| IdentityResolver | Evidence yields identities or review items. |

## Statement reference

Banks disagree on column names, date order and sign. Some write purchases as positive amounts and some as negative. For customer-perspective OFX amounts, purchases are always negative. Preserve source amounts. A paired PDF may provide balances, period, masked identity and FX details. A filename cannot establish the period.

Under the [OFX 2.3 credit card profile](https://financialdataexchange.org/wp-content/uploads/2025/12/OFX-Banking-Specification-v2.3.pdf#page=228), require account identity, currency and a verified ledger balance with its as-of date. Map posting date to DTPOSTED, initiation date to DTUSER when known, and signed amount to TRNAMT. Map the bank's own transaction ID to FITID and never invent one. A transaction without a bank ID is exported without a FITID, although the OFX standard requires one, so strict readers may reject the file. Do not guess a balance or derive a financial date from the filename.

Release only verified required fields or human-confirmed values that pass revalidation. A missing balance or unresolved amount blocks that account's export.
