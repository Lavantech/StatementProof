# Changelog

Every change that you notice when you use StatementProof is listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). The [release guide](docs/release/README.md#versions-and-tags) says what each number means.

## [Unreleased]

### Added

- Read PDF credit card statements from any bank with a cloud or a local AI model that you choose. A cloud model gets the pages with names, merchants and amounts hidden.
- Check every statement before it is recorded. Every transaction has to be printed on the page, and all of them have to add up from the opening to the closing balance.
- Export only what is new or corrected, as OFX, CSV or XLSX. Every file is read back and compared before it appears in your folder.
- Keep the bank's own transaction ID when the PDF prints one, so that a budget program recognizes a transaction it already has. Nothing is made up when there is none.
- Warn when a statement seems to be missing between two others.
- Ask you in a form inside the conversation when something is missing. The model never sees your answers or a transaction.
- Measure how well a model reads made-up statements, with `statementproof measure-model`.
- Set everything up with `statementproof setup`, including the AI model, and install with Homebrew.
- Use one workspace from several assistants at the same time.
- Run on a home server in Docker, for assistants on your other devices.

### Changed

- Be asked whether purchases and payments are the right way round when a PDF marks no payment and some amounts cancel each other out.

### Removed

- Reading CSV statements. Every statement is read from its PDF now, so every workspace needs an AI model. Statements that you exported before stay recorded. Jobs that were started before the update are forgotten, and so are your answers about CSV files. The export formats are the same as before.
- The setting `ai = "cloud_with_full_text"`. A cloud model always gets the pages with names, merchants and amounts hidden. Write `ai = "cloud"` instead.

[Unreleased]: https://github.com/Lavantech/StatementProof/commits/main
