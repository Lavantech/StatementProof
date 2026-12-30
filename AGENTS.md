# Rules for coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. Run `sh scripts/check.sh` before you say a change is done, and `sh scripts/check_tests_notice_broken_code.sh <base branch>` before you open a pull request. CI runs both. Run `prek install` once in a new clone, and never commit or push with `--no-verify`.

These mistakes happened more than once. A check now fails when they come back.

| Mistake | What fails |
| --- | --- |
| A wrong amount, date, sign or name reaches an export | `tests/made_up_statements/` |
| A file or transaction disappears without a word | `tests/made_up_statements/` |
| One bad file stops every other statement | `tests/made_up_statements/` |
| A small file takes minutes or gigabytes | `crates/pdf-statements/tests/pdf_statements_tests/untrusted_pdf_tests.rs` |
| A test passes although the code is broken | `scripts/check_tests_notice_broken_code.sh` |
| A comment in the code | `scripts/check_comments.sh` |
| A statement, database, key or card number in a commit | `scripts/check_private_data.sh` |

When you fix a mistake of one of these kinds, add the case to its check first and see it fail.

The owner has had to repeat the rules below. Only the comment ban has a check, so go through the list before you finish.

- Use stage names, never milestone numbers, in files and commit messages.
- "StatementProof" is one word. Crates are named `statementproof-*`.
- Name the file format, such as PDF or OFX, instead of a general word.
- Never name a financial institution. Code must work for statements from any bank.
- Name another project only when StatementProof uses it or a user needs it. Never name one as an origin, a comparison or an alternative, in files, issues, pull requests or commit messages.
- Tests live in `tests/`, never in `src/`.
- Test file names say what they cover.
- Never credit an AI assistant in a commit message, even when your tool adds it by default.
- Comments are banned, and `scripts/check_comments.sh` enforces it. An exception is a last resort. Follow the format in CONTRIBUTING.md and tell the owner about it.
- Commit or push only when the owner says so. Ask each time.
