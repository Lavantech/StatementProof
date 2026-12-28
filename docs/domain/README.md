# Domain vocabulary and contracts

## Implemented today

A **source** is one document. A **statement** groups evidence for an account and period. A **format** is the result of a trusted content detector. A routing plan only selects the next extraction step.

The application port `FormatDetector::detect` takes bytes and returns a `SourceFormat`. The only adapter so far is synthetic. `SourceFormat` names `Csv`, `Xlsx`, `Pdf` and `Unknown`. Naming a format does not mean a reader exists for it. The roadmap currently plans a reader for Wealthsimple CSV only. The caller of `plan_extraction` is responsible for account and period association and exact file deduplication. The function is pure and independent of discovery order.

| Sources after association | Plan |
| --- | --- |
| None | Review missing source |
| Any unrecognized layout | Review unsupported format |
| One CSV or one XLSX | Reader for that format |
| One CSV or one XLSX, plus one PDF | Reader for that format, with PDF evidence |
| One PDF only | PDF route subject to separate privacy authorization |
| More than one CSV or XLSX in any mix, or more than one PDF | Review ambiguous sources |

If an expected CSV changes layout, report the unknown format. Do not silently select PDF or send data to a model. Approval to attempt extraction never establishes verification.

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
