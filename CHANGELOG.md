# Changelog

Every change that you notice when you use StatementProof is listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html). The [release guide](docs/release/README.md#versions-and-tags) says what each number means.

## [Unreleased]

### Added

- Read credit card statements from any bank: a CSV with its PDF, a CSV alone, or a PDF alone.
- Check every statement before it is recorded. The transactions have to add up from the opening to the closing balance, and a CSV has to agree with its PDF.
- Read English and French column names and amounts in a CSV. Other names are matched once by you.
- Export only what is new or corrected, as OFX, CSV or XLSX. Every file is read back and compared before it appears in your folder.
- Warn when a statement seems to be missing between two others.
- Ask you in a form inside the conversation when something is missing. The model never sees your answers or a transaction.
- Read a PDF without a CSV with a local model or a cloud model that you choose. AI is off by default and never decides.
- Measure how well a model reads made-up statements, with `statementproof measure-model`.
- Set everything up with `statementproof setup`, and install with Homebrew.
- Use one workspace from several assistants at the same time.
- Run on a home server in Docker, for assistants on your other devices.

[Unreleased]: https://github.com/Lavantech/StatementProof/commits/main
