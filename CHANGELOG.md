# Changelog

Every change that you notice when you use StatementProof is listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). The [release guide](docs/release/README.md#versions-and-tags) says what each number means.

## [Unreleased]

### Added

- Read PDF credit card statements from any bank with the AI assistant you already use. It gets the pages with names, merchants, account numbers and amounts hidden. There is no API key, and you change the model in the assistant.
- Check every statement before it is recorded. Every transaction has to be printed on the page, and all of them have to add up from the opening to the closing balance.
- Export only what is new or corrected, as OFX, CSV or XLSX. Every file is read back and compared before it appears in your folder.
- Keep the bank's own transaction ID when the PDF prints one, so that a budget program recognizes a transaction it already has. Nothing is made up when there is none.
- Record the type of every transaction, such as a purchase, a cash advance or a payment, and the category when your bank prints one. OFX has no word for a purchase, so it is `POS` there and the note says `Purchase`.
- Recognize a purchase in another currency. The foreign amount, its currency and the exchange rate are exported exactly as your bank prints them.
- Read scanned statements, with the free program Tesseract on your computer. A form shows what was recognized, and you compare it with the paper before anything is exported.
- Name the currency once for a card whose statements leave it out. Every later statement of this card then has it.
- Warn when a statement seems to be missing between two others.
- Ask you in a form inside the conversation when something is missing. The model never sees your answers.
- Measure how well a model in Claude Code or Codex reads made-up statements, with `statementproof measure-model opus`. You choose how hard it thinks and how many statements it gets at once.
- Name any folder in the conversation. StatementProof asks you once whether it may read it. `statementproof folders` lists your permissions and takes them back.
- Choose where the exported files go. The first export asks you, or you name a folder in the conversation, and StatementProof creates it when it does not exist yet.
- Get deleted files back. When you export the same statements again, StatementProof looks whether their files still exist. It writes missing ones again without asking, and the assistant tells you the folder of the others.
- Install a ready-made program in seconds, with Homebrew or with one line for `curl`, on macOS and Linux.
- Connect Claude Code, Claude Desktop, Codex and the ChatGPT desktop app with `statementproof setup`. No configuration file is needed.
- Use StatementProof from several assistants at the same time.
- Keep thousands of statements in one folder. A PDF that is already recorded is recognized and not read again.
- Run on a home server in Docker, for assistants on your other devices.

### Changed

- Be asked whether purchases and payments are the right way round when a PDF marks no payment and some amounts cancel each other out.

### Removed

- The options `--statements`, `--exports` and `--state` of `statementproof setup`, which no longer writes a configuration file. A file that you have already is still used.
- Reading CSV statements. Every statement is read from its PDF now, so your assistant has to read it. Statements that you exported before stay recorded. Your answers about CSV files are forgotten. The export formats are the same as before.
- The tables `[workspaces.<name>]`. Move the settings of the table to the top of the configuration file. For a second workspace, [write a second file](docs/settings/README.md#keep-accounts-apart).
- The settings `ai`, `[ai.local]` and `[ai.cloud]`, with the API key. Your assistant reads the statements now. Remove these settings from your configuration file, because StatementProof refuses to start with a setting it does not know.

[Unreleased]: https://github.com/Lavantech/StatementProof/commits/main
