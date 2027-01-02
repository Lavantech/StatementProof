# StatementProof

[![Rust checks](https://github.com/Lavantech/StatementProof/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Lavantech/StatementProof/actions/workflows/ci.yml)
[![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#license)

**Turn the PDF statements of your credit card into files for your budget program, with the AI assistant you already use. It never sees your name, your shops or your amounts.**

```text
Printed on your statement    Mar 14  CORNER PHARMACY  $86.15
What your assistant gets     Mar 14  W1 W2  A3
What you import              2026-03-14  CORNER PHARMACY  -86.15
```

StatementProof runs on your computer. It needs no account, no API key and no access to your bank.

## Quick start

1. Install [Rust](https://rustup.rs/), then StatementProof, on macOS or Linux:

   ```sh
   cargo install --locked --git https://github.com/Lavantech/StatementProof statementproof-program
   ```

2. Connect your assistant, then restart it:

   ```sh
   statementproof setup
   ```

3. Ask in a new conversation:

   > Process all the statements in ~/Downloads/statements

A form asks you once whether StatementProof may read the folder, and where to save the files.

## What it does

- **Works with any bank** that gives you PDF statements.
- **Hides your data.** Merchants, names, account numbers and amounts become codes before the assistant gets a page. [See what stays readable](docs/ai/README.md#what-the-assistant-sees-of-a-page).
- **Checks the AI.** StatementProof reads the amounts and dates itself. A statement that does not add up to the cent is not exported.
- **Records the details**: both dates, the type of a transaction, foreign amounts, exchange rates and the bank's own ID, when they are printed.
- **Asks you** when something is missing, and names every file or month it could not include.
- **Exports nothing twice.** Each export holds only what is new or corrected.
- **Reads scans** with [Tesseract](https://tesseract-ocr.github.io/). You [compare each one with the paper](docs/questions/README.md#a-scanned-statement) before it is exported.

## What it supports

| | |
| --- | --- |
| Statements | Credit card statements as PDF, in English, in CAD, USD or AUD |
| Exports | [OFX, CSV and XLSX](docs/exports/README.md) |
| Assistants | Claude Code, Claude Desktop, Codex, the ChatGPT desktop app, and others that can start a local [MCP](https://modelcontextprotocol.io/) server |
| Models | [Results of twelve models](docs/ai/README.md#results) |
| Systems | macOS, Linux, and Docker for a home server |

## Learn more

- [Guides](docs/README.md): setup, settings, exports and how it is built
- [Security and privacy](SECURITY.md): what is protected, the limits, and how to report a flaw
- [Contributing](CONTRIBUTING.md): use made-up data only, and never post a real statement

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your choice.
