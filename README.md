# StatementProof

[![Rust checks](https://github.com/Lavantech/StatementProof/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Lavantech/StatementProof/actions/workflows/ci.yml)
[![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#license)

Turn credit card statements from any bank into files that your budget program can import, checked to the cent.

StatementProof runs on your own computer, and you use it through your AI assistant. It reads the CSV and PDF files you downloaded, checks that the transactions add up from the opening to the closing balance, and writes an OFX, CSV or XLSX file. The assistant's model never sees a transaction.

> [!IMPORTANT]
> There is no release yet, and [the release guide](docs/release/README.md) lists what is missing. Do not rely on StatementProof for your real finances until then.

## What it looks like

> **You:** Export my new statements.
>
> *The assistant calls StatementProof. For one CSV without a PDF, a form opens and asks for the balances on your statement. You fill it in.*
>
> **Assistant:** Two statements are in your export folder: 5 August to 4 September with 42 transactions, and 5 October to 4 November with 38. The statement between them seems to be missing. Download it from your bank and I can export it too.

## Features

- **Works with any bank.** When StatementProof does not know the column names of a CSV, you match them once.
- **Never guesses.** A CSV and its PDF have to agree, and every statement has to add up. If something is missing, it [asks you](docs/questions/README.md). If something contradicts, it does not export the statement.
- **Leaves nothing out in silence.** It tells you about rows it could not use, files it could not open and months that seem to be missing.
- **Exports nothing twice.** Each export holds only what is new or corrected since the last one.
- **Keeps your data at home.** It reads only the folders you name, and calls no other service unless you turn that on.
- **Uses AI only where you allow it.** A [local or cloud model](docs/ai/README.md) can read a PDF that has no CSV. It proposes, and StatementProof checks.

## Install

You need macOS or Linux and [Homebrew](https://brew.sh/).

```sh
brew tap lavantech/statementproof https://github.com/Lavantech/StatementProof
brew install --HEAD lavantech/statementproof/statementproof
statementproof setup
```

`setup` creates your folders and the configuration file. It connects Claude Code if that is installed, and prints the settings for other assistants. You can also [install it with Cargo](docs/setup/README.md#install-without-homebrew) or run it on a [home server](docs/homelab/README.md) with Docker.

## Use it

1. Download your statements from your bank as CSV, as PDF, or best as both. Put them into `~/StatementProof/statements`.
2. Ask your assistant to export your statements.
3. Answer the form if one opens.
4. Import the file from `~/StatementProof/exports` into your budget program.

## What it supports

| | |
| --- | --- |
| Statements | Credit card statements as CSV with PDF, CSV alone, or PDF alone with an AI model. No scanned PDFs. |
| Column names in a CSV | English and French. You match any other language once. |
| Exports | [OFX, CSV and XLSX](docs/exports/README.md) |
| Assistants | Claude Code and any other that supports the [Model Context Protocol](https://modelcontextprotocol.io/). It should be able to show [forms](docs/questions/README.md#an-assistant-without-forms). |
| Systems | macOS and Linux, and Docker for a home server |

## Privacy

Your statements, the database and the exports stay on your computer. The assistant gets counts, dates, states and reason codes, and [every field](docs/mcp/README.md) is listed. Your answers go from the form to StatementProof and not to the model. [Security and privacy](SECURITY.md) explains the limits, and how to report a flaw.

## Documentation

The [guides](docs/README.md) cover the setup, every setting, the exports, AI models and the home server. They also explain how StatementProof is built and why.

## Contributing

Bug reports and pull requests are welcome. Start with [Contributing](CONTRIBUTING.md), and use made-up data only. Never post a real statement.

## License

StatementProof is available under the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your choice.
