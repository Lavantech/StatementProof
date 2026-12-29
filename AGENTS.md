# Rules for coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. Run `sh scripts/check.sh` before you say a change is done. CI runs the same script.

The owner has had to repeat these rules. No check enforces them, so go through the list before you finish.

- Use stage names, never milestone numbers, in files and commit messages.
- "SyncEngine" is one word. Crates are named `syncengine-*`.
- Name the source format, such as CSV, instead of a general word.
- Tests live in `tests/`, never in `src/`.
- Test file names say what they cover.
- Never credit an AI assistant in a commit message, even when your tool adds it by default.
- Comment only what the code can't say. Older files still have comments that repeat the code, so don't copy them.
- Commit or push only when the owner says so. Ask each time.
