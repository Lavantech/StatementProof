# Security and privacy

**Development only.** The current code is a set of Rust libraries that read statement files from folders the owner names, then parse and compare them in memory. They write no files. Sensitive storage, provider integrations, review authentication and export controls are planned. Do not use this checkout as a financial data store.

Report concerns privately to a project owner. Include a minimal synthetic reproducer and the affected revision. Never attach real statements, tokens, account identifiers or raw logs. Public disclosure and release procedures must be established before publication.

## Opening files

Each workspace has its own list of authorized folders, and only files inside them are opened. `cap-std` resolves every path from the open folder, one step at a time. A path with `..`, an absolute path or a link that leads outside is refused, even when a file is replaced by a link after it was listed. Two declared folders may not overlap, so a file cannot belong to two workspaces. A hard link cannot be told apart from an ordinary file, so do not create one in an authorized folder for a file that should stay private.

Files are opened for reading only. Nothing is written, moved or deleted, and no write permission is needed. Only names that end in `.csv`, `.pdf` or `.xlsx` are opened. Other files and hidden files are counted, never read. A file over 20 MB is refused, and so is a workspace with more than 10,000 files and folders. File names can hold account digits, so debug output leaves them out.

## Reading a PDF

A PDF is untrusted input, even when it comes from a bank. The reader refuses a file over 20 MB or 100 pages, a page over 10,000 words, and a document over 100,000 words. Before it reads a page, it counts the text the page would draw, including drawings that repeat or nest, and stops at 500,000 bytes. This keeps a small file from using gigabytes of memory. It stops after 10 seconds, checked between steps, so one slow step can run past that limit.

A damaged file, a file that had to be repaired, a file with text left out and a file that needs a password are all refused, never partly used. Text drawn in the PDF's invisible mode and rotated text are ignored. Text hidden in another way, such as white on white or under an image, is still read. A scanned page among readable pages is not noticed, so its transactions show up as differences from the CSV. A PDF cannot run scripts, open links or load other files here.

## Required boundaries for later stages

- Treat document content as untrusted data. Bound parsing resources and forbid document-directed tool use.
- Mount the inbox read-only. Publish validated exports atomically in a separate outbox.
- Keep application state isolated by workspace. Do not log financial values or statement text. Encrypted retention of original documents requires explicit opt-in. Never delete user-owned sources.
- Keep provider access disabled by default. Independently minimize MCP responses, even if the document reader runs locally. Human review needs authenticated access bound to the specific workspace and revision.
- Use synthetic fixtures in CI. Ignore patterns reduce accidental inclusion but do not detect sensitive data embedded in source, documentation or arbitrary files.
