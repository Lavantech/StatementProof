# Security and privacy

**Development only.** The current code is a set of Rust libraries that route and parse documents already in memory. They open no files. File permissions, sensitive storage, provider integrations, review authentication and export controls are planned. Do not use this checkout as a financial data store.

Report concerns privately to a project owner. Include a minimal synthetic reproducer and the affected revision. Never attach real statements, tokens, account identifiers or raw logs. Public disclosure and release procedures must be established before publication.

## Required boundaries for later stages

- Treat document content as untrusted data. Bound parsing resources and forbid document-directed tool use.
- Only open authorized workspace paths. Reject escapes, links outside the allowed root and requests for undeclared folders. Mount the inbox read-only. Publish validated exports atomically in a separate outbox.
- Keep application state isolated by workspace. Do not log financial values or statement text. Encrypted retention of original documents requires explicit opt-in. Never delete user-owned sources.
- Keep provider access disabled by default. Independently minimize MCP responses, even if the document reader runs locally. Human review needs authenticated access bound to the specific workspace and revision.
- Use synthetic fixtures in CI. Ignore patterns reduce accidental inclusion but do not detect sensitive data embedded in source, documentation or arbitrary files.
