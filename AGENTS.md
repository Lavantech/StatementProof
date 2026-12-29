# Rules for coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. Run `sh scripts/check.sh` before you say a change is done, and `sh scripts/check_tests_notice_broken_code.sh <base branch>` before you open a pull request. CI runs both.

The owner has had to repeat these rules. Only the comment ban has a check, so go through the list before you finish.

- Use stage names, never milestone numbers, in files and commit messages.
- "SyncEngine" is one word. Crates are named `syncengine-*`.
- Name the source format, such as CSV, instead of a general word.
- Never name a financial institution. Code must work for statements from any bank.
- Tests live in `tests/`, never in `src/`.
- Test file names say what they cover.
- Never credit an AI assistant in a commit message, even when your tool adds it by default.
- Comments are banned, and `scripts/check_comments.sh` enforces it. An exception is a last resort. Follow the format in CONTRIBUTING.md and tell the owner about it.
- Commit or push only when the owner says so. Ask each time.
