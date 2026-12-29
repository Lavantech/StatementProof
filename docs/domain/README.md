# Domain vocabulary and contracts

## Implemented today

A **source** is one document. A **statement** groups evidence for an account and period. A **format** is the result of a trusted content detector. A routing plan only selects the next extraction step.

The application port `FormatDetector::detect` takes bytes and returns a `SourceFormat`. It must return `Unknown` for a layout it does not recognize, and it must not do I/O or call a model. The only adapter so far is synthetic. `SourceFormat` names `Csv`, `Xlsx`, `Pdf` and `Unknown`. Naming a format does not mean a reader exists for it. The roadmap currently plans a reader for Wealthsimple CSV only, so any group containing an XLSX file goes to review. The caller of `plan_extraction` is responsible for account and period association and exact file deduplication. The function is pure and independent of discovery order.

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
| `Transaction` | A posting date, an optional transaction date, the source description, the source amount and the customer-perspective amount. |

The reader for each bank layout states whether purchases are positive or negative in the source. `Transaction` keeps the source amount and derives the customer amount from it, where purchases are negative and payments and refunds are positive. A missing transaction date stays missing. Transactions cannot be compared with `==`, because two genuine purchases can match in every field.

A `Transaction` is not verified. Debug output for `Money` and `Transaction` hides amounts, dates and descriptions, and error messages never contain them. Classification, exchange rates, evidence and identity are not modeled yet.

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
| StatementParser, DocumentReader, AiProvider | Versioned CSV or XLSX inputs or permitted document chunks yield candidates with provenance. Unsupported or failed reads cannot yield verified records. |
| TransactionNormalizer, VerificationRule | Source fields yield exact normalized values and per-field checks. Preserve unknowns and contradictions. |
| IdentityResolver, CategoryProvider | Evidence yields identities or review items. Optional categories use an approved vocabulary and may remain Unknown. |
| TransactionRepository, CheckpointStore | Workspace-scoped revisions and job progress must be retry-safe. Report durability limits for each mode. |
| ExportWriter, ExportValidator | Eligible revisions yield a candidate OFX artifact. Independently check structure, counts, signs, dates and balances before publishing. |

## Wealthsimple credit card reference

The observed CSV fields are `transaction_date`, `post_date`, `type`, `details`, `amount` and `currency`. Confirm the layout before applying a bank-specific sign convention. In the observed debt-positive format, invert the sign for customer-perspective OFX amounts. Preserve source amounts. A paired PDF may provide balances, period, masked identity and FX details. A filename cannot establish the period.

Under the [OFX 2.3 credit card profile](https://financialdataexchange.org/wp-content/uploads/2025/12/OFX-Banking-Specification-v2.3.pdf#page=228), require account identity, currency and a verified ledger balance with its as-of date. Map posting date to DTPOSTED, initiation date to DTUSER when known, and signed amount to TRNAMT. Prefer bank FITID values. Document local compatibility identifiers separately. Do not guess a balance or derive a financial date from the filename.

Release only verified required fields or human-confirmed values that pass revalidation. A conflicting optional category can remain unknown. A missing balance or unresolved amount blocks that account's export.
