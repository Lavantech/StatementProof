# Security and privacy

**Development only.** The program reads statement files from folders the owner names, then parses and compares them in memory. The only files it writes are OFX exports in the outbox and a database in the state folder, both named by the owner. It answers one assistant over standard input and output, opens no network port and calls no other service. Provider integrations and review authentication are planned. Do not use this checkout as a financial data store.

Report concerns privately to a project owner. Include a minimal synthetic reproducer and the affected revision. Never attach real statements, tokens, account identifiers or raw logs. Public disclosure and release procedures must be established before publication.

## Opening files

Each workspace has its own list of authorized folders, and only files inside them are opened. `cap-std` resolves every path from the open folder, one step at a time. A path with `..`, an absolute path or a link that leads outside is refused, even when a file is replaced by a link after it was listed. Two declared folders may not overlap, so a file cannot belong to two workspaces. A hard link cannot be told apart from an ordinary file, so do not create one in an authorized folder for a file that should stay private.

Statement files are opened for reading only. Nothing in their folders is written, moved or deleted, and no write permission is needed there. Only names that end in `.csv`, `.pdf` or `.xlsx` are opened. Other files and hidden files are counted, never read. A file over 20 MB is refused, and so is a workspace with more than 10,000 files and folders. File names can hold account digits, so debug output leaves them out.

## Writing an export

Each workspace has one outbox, and it may not overlap any other folder of any workspace. Only a statement whose CSV and PDF agree is exported. The OFX file is read back by separate code and compared with the verified statement before it is published. A file that differs in any way is never published.

A file appears in the outbox complete or not at all. An existing file is never overwritten. Publishing the same content again changes nothing. Only the owner's user account can read or write the file. It is not encrypted. It holds dates, amounts, descriptions, any transaction IDs from the bank and the last four digits of the account number, never the full number. Its name holds those four digits and the balance date.

## Keeping state

Each workspace has one state folder with its own SQLite file, so no query can reach another workspace. It may not overlap any other declared folder. Only the owner's user account can read or write the file, and a link in its place is refused.

The file is not encrypted. It holds the dates, amounts, descriptions, transaction IDs and balances of recorded statements, the last four digits of account numbers, fingerprints of source files and the names of exported files. It never holds a source document, a full account number or a source file name. Keep the state folder on an encrypted disk, and treat its backups like bank statements.

[Retention](docs/architecture/README.md#storage-and-trust) can forget the transactions of a statement some days after its export. SQLite then overwrites them in the file. Copies in backups, file system snapshots or unused disk blocks are out of its reach.

## Answering an assistant

What an assistant sees usually leaves the computer, because its model runs elsewhere. So the MCP server answers with counts, statement periods, states and reason codes only. [Every field](docs/mcp/README.md#what-the-assistant-sees) is listed, and a test fails when one is missing from that list. Another test looks for merchants, amounts, account digits, file names and folders in every answer.

No tool takes a path, approves a statement, changes a transaction or changes a setting. Text in a statement never reaches the assistant, so a statement cannot give it instructions. The folders and the rule for missing posting dates come only from the configuration file.

An assistant with access to files or a terminal could open the folders directly, or change the configuration file. SyncEngine cannot prevent that. Keep both outside its reach.

## Reading a PDF

A PDF is untrusted input, even when it comes from a bank. The reader refuses a file over 20 MB or 100 pages, a page over 10,000 words, and a document over 100,000 words. Before it reads a page, it counts the text the page would draw, including drawings that repeat or nest, and stops at 500,000 bytes. This keeps a small file from using gigabytes of memory. It stops after 10 seconds, checked between steps, so one slow step can run past that limit.

A damaged file, a file that had to be repaired, a file with text left out and a file that needs a password are all refused, never partly used. Text drawn in the PDF's invisible mode and rotated text are ignored. Text hidden in another way, such as white on white or under an image, is still read. A scanned page among readable pages is not noticed, so its transactions show up as differences from the CSV. A PDF cannot run scripts, open links or load other files here.

## Required boundaries for later stages

- Treat document content as untrusted data. Bound parsing resources and forbid document-directed tool use.
- Mount the inbox read-only.
- Keep application state isolated by workspace. Do not log financial values or statement text. Encrypted retention of original documents requires explicit opt-in. Never delete user-owned sources.
- Keep provider access disabled by default. Human review needs authenticated access bound to the specific workspace and revision.
- Use synthetic fixtures in CI. Ignore patterns reduce accidental inclusion but do not detect sensitive data embedded in source, documentation or arbitrary files.
