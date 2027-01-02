# StatementProof

[![Rust checks](https://github.com/Lavantech/StatementProof/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Lavantech/StatementProof/actions/workflows/ci.yml)
[![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#license)

**Want the best AI to read your bank statements, without showing it who you are, where you shop or what you spend?**

StatementProof is a tool for the AI assistant you already use. Ask for your statements, and it turns the PDFs of your credit card into files that your budget program can import. The assistant reads the pages, but names, merchants, account numbers and amounts are codes by then. What it reads is checked against the PDF, to the cent. A statement that does not add up is not exported.

```text
Printed on your statement    Mar 14  CORNER PHARMACY  $86.15
What your assistant gets     Mar 14  W1 W2  A3
What you import              2026-03-14  CORNER PHARMACY  -86.15
```

It runs on your own computer. There is no account, no API key and no other service.

> [!IMPORTANT]
> There is no release yet, and [the release guide](docs/release/README.md) lists what is missing. Do not rely on StatementProof for your real finances until then.

## Why it exists

I wanted my card transactions in my finance app. The usual ways are a third-party service that connects to my bank, or an AI that reads my statements and then knows everything I buy. I wanted neither.

My bank already gives me a PDF that holds all of it. So StatementProof needs no access to a bank. It lets my assistant find the transactions on a page, and does the reading of amounts, the adding up and the checking itself.

## What it looks like

> **You:** Process all the statements in ~/Downloads/statements.
>
> *A form asks whether StatementProof may read that folder. You accept. The assistant reads the pages with names and amounts hidden. One PDF does not say its currency, so another form asks for it. You fill it in.*
>
> **Assistant:** Two statements are in your export folder: 5 August to 4 September with 42 transactions, and 5 October to 4 November with 38. The statement between them seems to be missing. Download it from your bank and I can export it too.

## Features

- **Works with any bank.** Almost every bank lets you download statements as PDF, and nothing here depends on the layout of one of them.
- **Never guesses.** Every transaction has to be printed on the page, and every statement has to add up. If something is missing, it [asks you](docs/questions/README.md). If something contradicts, it does not export the statement.
- **Leaves nothing out in silence.** It tells you about statements that wait, files it could not open and months that seem to be missing.
- **Exports nothing twice.** Each export holds only what is new or corrected since the last one. A file that you deleted is written again.
- **Hides your data from the AI.** Dates and the words of every statement stay readable, and [this list](docs/ai/README.md#what-the-assistant-sees-of-a-page) names the rest. No setting turns that off.
- **Does not trust the AI.** The assistant only points to text on the page. StatementProof reads the amounts and dates itself and checks them.

## Quick start

1. **Install it** on macOS or Linux, with [Homebrew](https://brew.sh/):

   ```sh
   brew tap lavantech/statementproof https://github.com/Lavantech/StatementProof
   brew install lavantech/statementproof/statementproof
   ```

   or without it:

   ```sh
   curl -fsSL https://github.com/Lavantech/StatementProof/releases/latest/download/install.sh | sh
   ```

2. **Connect your assistants.** This finds Claude Code, Claude Desktop, Codex and the ChatGPT desktop app. Restart yours afterwards. The `curl` line prints this command with its full path if your shell needs it.

   ```sh
   statementproof setup
   ```

3. **Ask for your statements** in a new conversation, wherever you saved them.

   > Process all the statements in ~/Downloads/statements

   You permit the folder once. The first export asks where to save the files for your budget program, or you [name a folder](docs/exports/README.md#where-the-files-go) right away.

The two ways to install work from the first release on. Until then, [build it from source](docs/setup/README.md#build-it-from-source).

## What it supports

| | |
| --- | --- |
| Statements | Credit card statements as PDF, in English and in CAD, USD or AUD. A [scan](docs/questions/README.md#a-scanned-statement) needs the free program [Tesseract](https://tesseract-ocr.github.io/) and your confirmation. |
| Exports | [OFX, CSV and XLSX](docs/exports/README.md) |
| Assistants | Claude Code, Claude Desktop, Codex, the ChatGPT desktop app and any other that can start a local server of the [Model Context Protocol](https://modelcontextprotocol.io/), with the model you chose there. It should be able to show [forms](docs/questions/README.md#an-assistant-without-forms). A chatbot in the browser cannot reach a program on your computer. |
| Systems | macOS and Linux, and Docker for a home server |

## Privacy

Your statements, the database and the exports stay on your computer. The assistant gets the text of the pages with [names and amounts hidden](docs/ai/README.md#what-the-assistant-sees-of-a-page), and otherwise counts, dates and reason codes. [Every field](docs/mcp/README.md) is listed. Your answers go from the form to StatementProof and not to the model. [Security and privacy](SECURITY.md) explains the limits, and how to report a flaw.

## Documentation

The [guides](docs/README.md) cover the setup, every setting, the exports, what the AI sees and the home server. They also explain how StatementProof is built and why.

## Contributing

Bug reports and pull requests are welcome. Start with [Contributing](CONTRIBUTING.md), and use made-up data only. Never post a real statement.

## License

StatementProof is available under the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your choice.
