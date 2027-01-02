# Domain vocabulary and contracts

## Implemented today

A **statement** is one PDF from a bank. It covers one account and one period. An **entry** is a transaction that code found on the PDF. A **proposal** is a transaction that the assistant read on it. A **row** is a proposal whose dates and amount code could read. A statement is **verified** when its rows pass every check.

### Taking in files

The application port `StatementSource` lists the files of the permitted folders and reads one of them. `StatementFolders` implements it for local folders. [Security](../../SECURITY.md#opening-files) describes what is refused.

`take_in_statements` takes a source and an `EvidenceReader`. It returns a `StatementIntake`.

| Field | Meaning |
| --- | --- |
| `statements` | One `StatementPdf` for each file, with its SHA-256 fingerprint and what the reader found, or why the reader refused it. |
| `duplicates` | Files with the same fingerprint as an earlier one. They are not read again. |
| `refused` | Files that could not be opened, with the reason. |
| `other_files` | How many files are not named `.pdf`. They are never opened. Hidden files are not counted. |

Each PDF stands for itself. One that cannot be read or proven goes to review and never holds back another one. Nothing is concluded from a file name.

### Financial types

| Type | Guarantee |
| --- | --- |
| `Money` | Whole cents in an integer, tied to a currency. Adding different currencies or overflowing is an error. |
| `Currency` | CAD, USD or AUD, which all have 100 cents to the unit. Any other code is an error. |
| `Date` | A real calendar date without a time or time zone, from the `jiff` library. An impossible date is an error. |
| `EntryDates` | A posting date, a transaction date or both. A transaction without any date cannot be created. |
| `StatementPeriod` | A first and a last day, never in the wrong order. |
| `MaskedAccount` | The last four digits of an account number. The rest is dropped as soon as it is read. |
| `AmountOwed` | A statement balance in whole cents. Positive means the customer owes the bank. |
| `ForeignDetails` | The foreign amount, its currency and the exchange rate as printed. Each may be missing. A number stays a text, so no digit is lost. |
| `TransactionKind` | What a transaction is: a purchase, a cash advance, interest, a fee or another charge, or a payment, a refund or another credit. It also says whether the debt increases. |
| `Transaction` | The bank's own transaction ID when there is one, the dates, the kind, the description, the category when one is printed, the amount and the foreign details. |

The amount of a `Transaction` is the customer's side of it. Purchases are negative. Payments and refunds are positive. A missing date stays missing and is never filled from the other one. A missing transaction ID stays missing too, and StatementProof never makes one up.

A `Transaction` is not verified. Debug output for these types and for PDF evidence hides amounts, dates, descriptions, account digits and IDs, and error messages never contain them.

### Reading evidence from a PDF

The application port `EvidenceReader::read_evidence` takes the bytes of a PDF and returns `StatementEvidence` or an `EvidenceProblem`, which says why the file was refused. Each fact is one of these.

| Evidence | Meaning |
| --- | --- |
| `Found` | One value, with the page it came from. |
| `NotFound` | The PDF does not state it in a form the reader understands. |
| `Conflicting` | The PDF states different values. Each one is listed with its page, and no value is chosen. |
| `Confirmed` | The PDF leaves a gap, and the owner filled it. The reader never returns this. |

`PdfStatementReader` knows no bank by name. It places words by their position on the page and works from common labels. It uses no AI. It also returns the text of every page that shows an amount, for [the AI reading](#reading-transactions-with-ai).

- **Balances** follow a label such as `Previous balance` or `New balance`, beside it or below it. A balance in the customer's favour is negative. An amount without cents is not read.
- **The period** follows a label such as `Statement period`, or lies between an `Opening date` and a `Closing date`, or stands alone as a range of two dates. A numeric period that reads as two different ranges is conflicting.
- **The balance date** is the date printed with the closing balance, and otherwise the last day of the period.
- **The account** follows an account label. Without one, a card label or a masked number is used. A long number without a label or a mask is ignored.
- **The currency** comes from a balance or the heading of the amount column. A PDF often leaves it out. It is then the currency of the recorded statements with the same account digits, when they all have one and the same. Otherwise the owner names it, once for a card.
- **Entries** are lines that start with one or two dates, or with a running number before them, and end with an amount. A date without a year takes it from the period.
- **Transaction IDs** stand in a table under a heading such as `Reference number`, `Ref. no.` or `Transaction ID`. Only text under that heading counts, and only when it is a code with a digit or a number in groups. An amount, or text that reaches into the next column, does not count. An ID with fewer than six letters and digits is left out, because it is the number of a line or the end of a longer number and would come back in a later statement.
- **Only credit card statements are read.** The PDF must mention a minimum payment, a credit limit or available credit.

[Security](../../SECURITY.md#reading-a-pdf) lists the limits on size and work.

### Scanned statements

A PDF is a scan when none of its pages has visible text and a picture covers at least half of a page. An invisible text that a scanner added does not count, because nobody can see whether it is right. A PDF with readable pages is never a scan. A picture among them is not read, and the totals show when a transaction was on it.

`StatementReaderWithScans` reads a PDF like `PdfStatementReader` does, and gives the pictures of a scan to a `TextRecognition`. The crate `tesseract` implements that trait with the program Tesseract on the owner's computer. What comes back takes the same way as printed text: the words are hidden, the assistant reads the pages, and every check applies.

- **A scan is never proven by its totals alone.** A misread account digit, date or merchant still adds up. `assess_pdf` blocks a scan with `ScanNotConfirmed` after every other check passed, until the owner has compared the account, the period, both balances and every transaction with the paper.
- **The recognition may be wrong, the owner decides.** The owner's facts replace the recognized ones, and the transactions still have to add up with them.
- **Two kinds of misreading are put right**, because they have only one meaning: a month without a space before its day, such as `Nov16`, and another mark in place of a decimal point, such as `84:75`.
- **A page needs one picture** with at least 1,600 pixels on its short side, which is about 200 dpi. It is turned upright first when the PDF says that it lies on its side.
- **Scans take seconds and not milliseconds.** One call of a tool starts new ones for 20 seconds at most. The others are `ScanWaiting`, and the next call goes on with them.

### Reading transactions with AI

Banks print transactions in too many ways for fixed rules, so the owner's assistant reads them. What it returns is a proposal until it passes every check. `unread_pages` names the pages that have no reading yet, `HiddenPage` replaces their words, and `record_reading` checks and keeps what comes back. Two application ports divide the rest.

| Port | Task |
| --- | --- |
| `ProposalStore` | Keeps the proposals of each page, so no page is read twice. |
| `ProposalReader` | Turns proposals into `ProposedRow`s. `PdfStatementReader` implements it with the same code that reads dates and amounts elsewhere on the PDF. |

A `ProposedTransaction` holds text as printed, the lines it is printed on, and its `TransactionKind`. It holds no number and no parsed date. A `ProposedRow` holds its number and either a `Transaction` or a `RowProblem`, which never contains statement data.

- **A page is accepted** when every text is printed on the named lines. No line belongs to two transactions. The description stands on or beside a line with the date or the amount. Two dates need two places on the page, and a separate sign such as `CR` may not be left out. Otherwise the assistant gets a `Misreading` with its `Mistake`, never the printed text. After three wrong readings of a page the statement goes to review.
- **Amounts** take their value from the print and their meaning from the kind. A printed minus or `CR` on something that increases the debt makes the row unreadable.
- **Dates** without a year take it from the period. When the order of day and month is not certain, the order that makes more rows readable is used. If both read the same number of rows, the rows whose dates differ are unreadable. A posting date outside the period is unreadable too.
- **The kind** comes from the page when a whole column on the lines of the transaction names it, such as `Cash advance`, and it has the same direction as what the assistant says. Otherwise the assistant's word counts.
- **The category** must fill whole columns on the lines. The description does not count as one, so a model cannot take a category out of the name of a shop.
- **The bank's transaction ID** never comes from the assistant. A transaction gets the ID that code found on its lines, exactly as it is printed. With no ID there, or with two, it has none.

Only pages without kept proposals are given out. When two assistants read the same page at once, the first kept reading counts. When every page of a statement was read and the comparison below finds a mistake in the reading, `find_misreadings` names it. `discard_wrong_reading` then forgets the kept proposals once, so that the assistant reads the statement again. After that only the owner can ask for another reading.

### Comparing the transactions with the PDF

`reconcile` takes the `ProposedRow`s and the `StatementEvidence` of the same PDF. It returns a `Reconciliation` with a list of `Finding`s. It changes nothing and never picks a side.

| Finding | Meaning |
| --- | --- |
| `NotFound`, `Conflicting` | A fact that the export needs is missing from the PDF or contradicts itself. |
| `RowUnread` | A date or an amount that AI read is not clear, or its sign contradicts the kind. |
| `RowNotOnPdf` | A row matches no entry, and it cancels another such row or they total zero, so the balances cannot prove it. |
| `EntryNotRead` | Code found an entry that no row matches. |
| `BalanceDateOutsidePeriod` | The balance date falls outside the period. |
| `BalanceChangeDiffers` | The opening balance plus every row does not give the closing balance. |
| `PostingDateMissing` | A row has only a transaction date, or its posting date is not proven. |
| `DirectionUnproven` | The balances and the signs on the PDF do not show whether a row is a purchase or a payment. |

Every row counts. Without a clear period only the missing facts are reported, because no date can be checked without it.

A row and an entry match when their amounts and dates agree. Banks print charges as positive or negative amounts, and a single date may be the transaction date or the posting date. The comparison tries each reading for the whole statement and keeps the one with the fewest differences. When a PDF prints no negative amount at all, amounts are compared without their sign.

When a PDF prints two dates for a transaction, the earlier one is the transaction date and the later one is the posting date. A posting date that only the assistant names is listed in `unproven_posting_dates` and counts as a transaction date.

### Purchase or payment

The two balances prove the direction of most transactions, because one wrong direction changes the total. They prove nothing when wrong directions cancel each other out.

- **The PDF prints a sign on at least one entry.** The signs then have to agree with what AI read, so the comparison finds a swap.
- **The PDF prints no sign.** A row is `DirectionUnproven` when another row has exactly the same amount in the other direction. Every row is when they total zero.

The owner sees these transactions with the direction AI read and confirms them. Without a sign, three or more rows can still cancel out exactly, such as two purchases that together equal one payment. That case is not noticed yet, and the [AI guide](../ai/README.md#what-the-checks-cannot-prove) names it.

### Verifying a statement

`VerifiedStatement::verify` runs the comparison itself and returns either a `VerifiedStatement` or every finding. `assess_pdf` adds the check of the direction and the comparison with what is recorded. A writer only accepts a `VerifiedStatement`, so it never receives unverified data.

- **A missing posting date** blocks the export until the owner agrees to use transaction dates as posting dates. The setting applies to every statement and is off by default.
- **Descriptions** keep their first 255 characters. A control character becomes a space, because XML cannot hold it.

### Decisions of the owner

An `OwnerDecision` belongs to one PDF, by its fingerprint, and has a revision. It holds a `ConfirmedStatement`, the facts that the owner copied from the PDF, such as a balance. `ConfirmedStatement::fill_gaps` puts a fact where the PDF has `NotFound` or `Conflicting`. It never replaces a `Found` value. When the PDF shows several account numbers, only one of them is accepted. On a scan, where a character can be misread, the owner's facts replace what was recognized.

Three questions cannot be settled by a check, so the owner answers them with a `Confirmation`.

| Confirmation | Needed when |
| --- | --- |
| `Direction` | The PDF [does not prove](#purchase-or-payment) which transactions are purchases and which are payments. |
| `NoBankIds` | The bank gave one transaction ID to several transactions. The statement is then exported without IDs. |
| `Scan` | The PDF is a [scan](#scanned-statements). Needed for every one, also when everything adds up. |

`decide` accepts a decision only when all of these hold.

- It is the next revision. Two decisions on the same revision never both count.
- It answers something new.
- The PDF is still the same.
- With the answer, the statement passes every check.

`process_statements` applies the latest decision and verifies the statement again, so a saved decision is never proof by itself. Only the owner can decide. The assistant cannot. The application port `DecisionStore` describes the storage, and the database refuses to change a saved decision. Reading a PDF again takes back a confirmed direction and a confirmed scan.

### Remembering statements

A statement is identified by its account digits, currency and period. `compare_with_history` decides what a verified statement means next to the recorded ones.

| Result | When |
| --- | --- |
| `New` | No recorded statement of this account and currency shares a day with it. Two statements may meet on one day when the closing balance of one is the opening balance of the other. |
| `Unchanged` | The same statement with the same transactions, in any order. Nothing is written. |
| `Corrected` | The same statement, every transaction has one recorded partner, and something differs. This becomes the next revision. |
| `Conflict` | It shares other days with a recorded statement, its transactions cannot all be paired, or its details were forgotten. It goes to review. |

A statement of the same account, period and balances is unchanged before any page is read, so its PDF is not given to an assistant again.

Transactions are paired by a bank ID that is unique on both sides, then by equal content, then by content that differs only in the kind, the category or the foreign details, then by a posting date and amount that is unique on both sides. Two purchases of one amount on one day with changed names are not guessed apart. Two different bank IDs are never paired. A bank ID counts only while the transaction still resembles the recorded one. When its date, amount and description all differ, or another recorded transaction is closer, the ID has moved. The statement then goes to review. An ID that the bank gave to two transactions of an account goes to review too, because a finance app would skip one of them. A correction can add a bank ID, a transaction date, a kind, a category or foreign details, and never loses one that was recorded.

The application port `StatementHistory` describes the storage, and `WorkspaceStore` implements it with SQLite. The database itself refuses to change a recorded revision. A stored statement is read back through `VerifiedStatement::from_record`, which checks that it still adds up.

### Statements that do not follow each other

`find_gaps` compares the recorded statements of each account and currency in the order of their periods. A `StatementGap` holds two consecutive statements whose balances do not meet, and the days between their periods if there are any.

| Balances | Days between the periods | Result |
| --- | --- | --- |
| Meet | Any | No gap |
| Do not meet | Some | A statement for these days is probably missing. |
| Do not meet | None | The two statements contradict each other. |

A gap never blocks an export. It is computed from what is recorded each time, so it disappears when the missing statement is recorded. A statement whose transactions were forgotten still counts, because its balances are kept.

### Processing statements

`process_statements` checks one PDF after the other and records each proven statement at once. A blocked statement goes to review and the next one continues. Each `ItemResult` is `New`, `Unchanged`, `Corrected` or `NeedsReview` with a set of `ReviewCause`s. A cause has a stable code, such as `closing_balance_not_found`, and never contains statement data.

### Review causes

| Code | Why the statement waits |
| --- | --- |
| `pdf_unreadable` | The PDF is damaged, or some of its text cannot be read. |
| `pdf_needs_password` | The PDF is protected with a password. |
| `pdf_without_text` | The PDF has no visible text, and no page is a scan. |
| `scan_needs_tesseract` | The PDF is a scan, and Tesseract is not installed. |
| `scan_waiting` | The scan is not turned into text yet. The next call of a tool goes on. |
| `scan_unclear` | The scan has too few pixels, several pictures on a page or a page that cannot be recognized, or its text does not look like a credit card statement. |
| `scan_not_confirmed` | The scan adds up, and the owner has not compared it with the paper. |
| `pdf_too_large` | The PDF is over a [limit](../../SECURITY.md#reading-a-pdf) on size, pages, text or reading time. |
| `pdf_not_a_statement` | StatementProof does not recognize the PDF as a credit card statement. |
| `pages_not_read` | The assistant has not read every page of the PDF, or could not read one. |
| `ai_row_unread` | A date, an amount, the foreign currency or the exchange rate of a transaction read by AI is not clear, or a sign contradicts what AI says it is. |
| `ai_row_not_on_pdf` | AI read transactions that cancel each other out, and StatementProof cannot find them on the PDF. |
| `pdf_entry_not_read_by_ai` | StatementProof sees a transaction on the PDF that AI left out. |
| `account_not_found`, `period_not_found`, `opening_balance_not_found`, `closing_balance_not_found`, `balance_date_not_found`, `currency_not_found` | The PDF does not state this in a form StatementProof recognizes. |
| `account_conflicting`, `period_conflicting`, `opening_balance_conflicting`, `closing_balance_conflicting`, `balance_date_conflicting`, `currency_conflicting` | The PDF states this more than once, with different values. |
| `balance_date_outside_period` | The balance date is not in the statement period. |
| `balance_change_differs` | The transactions do not add up to the change between the two balances. |
| `direction_unproven` | The PDF does not prove which amounts are purchases and which are payments. |
| `posting_date_missing` | A transaction has no posting date, or the PDF does not prove the one it has. OFX needs one. |
| `bank_ids_repeat` | The bank gave the same transaction ID to different transactions. |
| `overlaps_another_statement` | The period shares days with another recorded statement of the account. |
| `differs_from_recorded` | The statement was recorded before, and its changed transactions cannot all be paired with the recorded ones. |
| `details_forgotten` | The transactions of the recorded statement were forgotten, so a change cannot be compared. |

### Exporting recorded statements

`export_statements` exports each recorded statement as one file for each chosen `ExportFormat`: OFX, CSV or XLSX.

| Scope | Contents |
| --- | --- |
| `NewAndCorrected` | Only transactions whose current revision is in no file of this format that counts. A statement without any is skipped. |
| `Everything` | Every transaction of every statement. |

`RecordedExport` names the file, its folder and the transactions in it, and its `FileState` says whether it counts. `check_exported_files` sets the state of the statements whose PDFs are processed.

| `FileState` | When | Counts |
| --- | --- | --- |
| `NotChecked` | The PDF is not among the processed ones, or the details are forgotten, so that nothing could be written again | Yes |
| `Exists` | The folder holds a file with this name. Also when the folder may not be read, or an older version did not note it. | Yes |
| `Gone` | The folder does not exist, or it holds no file with this name | No |

`find_earlier_exports` counts the statements whose files exist and that need no new one, by format and folder.

For each statement and format it writes the file, reads it back through `ExportReader`, compares every field with the verified statement, hands the file to the `Outbox` and records the export with its format. The first problem stops that file, and the next one continues. An interruption between publishing and recording is harmless, because the same export gives the same file.

An incremental OFX file still states the full statement's period and closing balance. A corrected transaction with a bank ID keeps the same FITID. A budget program may then update the text and keep the old amount, so the owner has to check a corrected amount there.

`OfxWriter` writes OFX 2.1.1 for one credit card statement.

| OFX field | Value |
| --- | --- |
| `ACCTID` | `XXXX` and the last four digits. The full number is never known. |
| `DTSTART`, `DTEND` | The first day of the period, and the day after its last day, because OFX does not count the end. |
| `DTPOSTED`, `DTUSER` | The posting date, and the transaction date when there is one. Every time is noon UTC, so no time zone from UTC-12 to UTC+11 moves the day. |
| `TRNAMT` | Purchases are negative. Payments and refunds are positive. |
| `TRNTYPE` | `POS` for a purchase and a refund, `CASH` for a cash advance, `INT` for interest, `FEE` for a fee and `PAYMENT` for a payment. Everything else is `OTHER`, also a transaction without a kind. The sign of `TRNAMT` tells the direction. |
| `FITID` | The bank's own transaction ID. It is left out when there is none. |
| `NAME`, `MEMO` | The description. OFX allows 32 characters in a name, so a longer one is shortened there and kept whole in the memo. The memo also names the kind in words, the category, the foreign amount, its currency and the exchange rate. OFX allows 255 characters in a memo, and a statement with a longer one does not fit the format. |
| `ORIGCURRENCY` | The exchange rate and the foreign currency. It is there only when the currency is a code of ISO 4217 and the foreign amount times the rate is within 1 % of the charge, because the field means exactly that. |
| `LEDGERBAL` | The closing balance, negative when the customer owes money, with its date. |
| `DTSERVER` | The balance date, not the current time, so the same statement always gives the same file. |

`CsvWriter` and `XlsxWriter` write one row for each transaction, with the same columns.

| Column | Value |
| --- | --- |
| `Posting date`, `Transaction date` | `2026-12-14` in CSV, a date cell in XLSX. The transaction date is empty when there is none. |
| `Type` | The kind in words, such as `Cash advance`. Empty for a statement that an older version recorded. |
| `Description` | Whole, at any length the format can hold |
| `Category` | As printed, or empty |
| `Amount` | As `TRNAMT` in OFX. A number cell in XLSX. |
| `Foreign amount`, `Foreign currency`, `Exchange rate` | As printed, as text, or empty |
| `Currency`, `Account ending` | The currency code and the last four digits, as text |
| `Transaction ID` | The bank's own ID as text, or empty |

A CSV cell cannot be marked as text. `CsvWriter` puts `'` before a description, a category or an ID that starts with `=`, `+`, `-` or `@`, and `CsvReader` takes it away again before the comparison. It does the same after a semicolon, a tab and a line break, where some spreadsheet programs start a new cell. An XLSX file names the balance date as its creation date, so the same statement always gives the same file.

The outbox is the folder from the configuration, or the one the owner chose last. Nothing is exported before there is one. A chosen folder that was deleted is created again at the same path. It adds the start of the file's SHA-256 fingerprint to its name, as in `card-1234-2026-12-14-139eeb3b.ofx`. The same export repeated is one file, and a different one gets a new name.

## Planned financial vocabulary

- **Account** belongs to one database. A masked identifier alone may be ambiguous.
- **Revision** is an immutable interpretation with a reason, origin and supporting evidence. Distinguish generated identifiers from bank-issued ones.
- **Evidence** identifies a page and line, the extraction method and the fields it supports. Inferences retain their origin.
- **Economic event** may link a transfer across accounts. The source entries remain independent. Never manufacture a counterpart.

## Statement reference

Banks disagree on wording, date order and sign. Some print purchases as positive amounts and some as negative. For customer-perspective OFX amounts, purchases are always negative. A filename cannot establish the period.

Under the [OFX 2.3 credit card profile](https://financialdataexchange.org/wp-content/uploads/2025/12/OFX-Banking-Specification-v2.3.pdf#page=228), require account identity, currency and a verified ledger balance with its as-of date. Map posting date to DTPOSTED, initiation date to DTUSER when known, and signed amount to TRNAMT. Map the bank's own transaction ID to FITID and never invent one. A transaction without a bank ID is exported without a FITID, although the OFX standard requires one, so strict readers may reject the file. Do not guess a balance or derive a financial date from the filename.

Release only verified required fields or human-confirmed values that pass revalidation. A missing balance or unresolved amount blocks that account's export.
