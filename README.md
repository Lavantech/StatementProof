# StatementProof

[![Rust checks](https://github.com/Lavantech/StatementProof/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Lavantech/StatementProof/actions/workflows/ci.yml)
[![License: MIT or Apache-2.0](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#license)

**Want the best AI to read your bank statements, without showing it who you are, where you shop or what you spend?**

StatementProof turns PDF credit card statements into files that your budget program can import. Before a page leaves your computer, names, merchants, account numbers and amounts become codes. What the AI answers is checked against the PDF, to the cent. A statement that does not add up is not exported.

```text
Printed on your statement    Mar 14  CORNER PHARMACY  $86.15
What a cloud AI gets         Mar 14  W1 W2  A3
What you import              2026-03-14  CORNER PHARMACY  -86.15
```

It runs on your own computer, and you use it through your AI assistant. The assistant never sees a transaction.

> [!IMPORTANT]
> There is no release yet, and [the release guide](docs/release/README.md) lists what is missing. Do not rely on StatementProof for your real finances until then.

## Why it exists

I wanted my card transactions in my finance app. The usual ways are a third-party service that connects to my bank, or an AI that reads my statements and then knows everything I buy. I wanted neither.

My bank already gives me a PDF that holds all of it. So StatementProof needs no access to a bank. It lets the AI find the transactions on a page, and does the reading of amounts, the adding up and the checking itself.

## What it looks like

> **You:** Export my new statements.
>
> *The assistant calls StatementProof. One PDF does not say its currency, so a form opens and asks for it. You fill it in.*
>
> **Assistant:** Two statements are in your export folder: 5 August to 4 September with 42 transactions, and 5 October to 4 November with 38. The statement between them seems to be missing. Download it from your bank and I can export it too.

## Features

- **Works with any bank.** Almost every bank lets you download statements as PDF, and nothing here depends on the layout of one of them.
- **Never guesses.** Every transaction has to be printed on the page, and every statement has to add up. If something is missing, it [asks you](docs/questions/README.md). If something contradicts, it does not export the statement.
- **Leaves nothing out in silence.** It tells you about statements that wait, files it could not open and months that seem to be missing.
- **Exports nothing twice.** Each export holds only what is new or corrected since the last one.
- **Hides your data from the cloud.** Dates and the words of every statement stay readable, and [this list](docs/ai/README.md#what-a-cloud-model-sees) names the rest. A model on your own computer sends nothing out at all.
- **Does not trust the AI.** The model only points to text on the page. StatementProof reads the amounts and dates itself and checks them.

## Install

You need macOS or Linux and [Homebrew](https://brew.sh/).

```sh
brew tap lavantech/statementproof https://github.com/Lavantech/StatementProof
brew install --HEAD lavantech/statementproof/statementproof
statementproof setup --cloud-model claude-opus-5-6 --provider anthropic --key-file ~/Private/ai-key
```

`setup` creates your folders and the configuration file. The options choose the AI model that reads your statements, and you can [use another one](docs/setup/README.md#choose-a-model), also on your own computer. It connects Claude Code if that is installed, and prints the settings for other assistants. You can also [install it with Cargo](docs/setup/README.md#install-without-homebrew) or run it on a [home server](docs/homelab/README.md) with Docker.

## Use it

1. Download your statements from your bank as PDF. Put them into `~/StatementProof/statements`.
2. Ask your assistant to export your statements.
3. Answer the form if one opens.
4. Import the file from `~/StatementProof/exports` into your budget program.

## What it supports

| | |
| --- | --- |
| Statements | Credit card statements as PDF, in English and in CAD, USD or AUD. No scanned PDFs. |
| AI models | Claude, OpenAI, or a local model in Ollama |
| Exports | [OFX, CSV and XLSX](docs/exports/README.md) |
| Assistants | Claude Code and any other that supports the [Model Context Protocol](https://modelcontextprotocol.io/). It should be able to show [forms](docs/questions/README.md#an-assistant-without-forms). |
| Systems | macOS and Linux, and Docker for a home server |

## Privacy

Your statements, the database and the exports stay on your computer. Only the AI model you chose gets the text of the pages, and a cloud model gets it with [names and amounts hidden](docs/ai/README.md#what-a-cloud-model-sees), unless you choose to send the full text. The assistant gets counts, dates, states and reason codes, and [every field](docs/mcp/README.md) is listed. Your answers go from the form to StatementProof and not to the model. [Security and privacy](SECURITY.md) explains the limits, and how to report a flaw.

## Documentation

The [guides](docs/README.md) cover the setup, every setting, the exports, AI models and the home server. They also explain how StatementProof is built and why.

## Contributing

Bug reports and pull requests are welcome. Start with [Contributing](CONTRIBUTING.md), and use made-up data only. Never post a real statement.

## License

StatementProof is available under the [MIT license](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your choice.
