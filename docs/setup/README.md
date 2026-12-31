# Setup

StatementProof runs on your computer. Your assistant starts it and talks to it over standard input and output, so it opens no network port. To reach it from other devices, set up a [home server](../homelab/README.md) instead.

## Install

**With [Homebrew](https://brew.sh/).** The full name tells Homebrew that you trust this formula.

```sh
brew tap lavantech/statementproof https://github.com/Lavantech/StatementProof
brew install lavantech/statementproof/statementproof
```

**Without Homebrew.** This line downloads the program for your system, compares it with its checksum and puts it into `~/.local/bin`. The licenses of the libraries inside go to `~/.local/share/doc/statementproof`. It needs no administrator rights and changes nothing else. [Read it](../../scripts/install.sh) first if you like.

```sh
curl -fsSL https://github.com/Lavantech/StatementProof/releases/latest/download/install.sh | sh
```

Both work from the first release on.

### Build it from source

This takes a few minutes. Install [Rust](https://rustup.rs/) and build the program with Cargo.

```sh
cargo install --locked --git https://github.com/Lavantech/StatementProof statementproof-program
```

## Connect your assistants

```sh
statementproof setup
```

It adds StatementProof to every assistant it finds and changes nothing else in their settings. Restart the assistant afterwards.

| Assistant | What `setup` changes |
| --- | --- |
| Claude Code | It runs `claude mcp add` for all your projects |
| Claude Desktop | `claude_desktop_config.json` |
| Codex and the ChatGPT desktop app, which share their settings | `~/.codex/config.toml`. Codex waits ten minutes for an answer instead of one, so that you have time to fill in a form. |

`--skip claude-code` leaves that assistant alone. The others are `claude-desktop` and `codex`. For any other assistant, copy the settings that `setup` prints. It has to run on your computer, because a chatbot in the browser cannot start a program there. An assistant on another device needs a [home server](../homelab/README.md).

Then start a new conversation and name the folder with your PDF statements.

> Process all the statements in ~/Downloads/statements

StatementProof asks you once whether it may read that folder, and once [where to save the files](../exports/README.md#where-the-files-go). Your assistant [reads the statements](../ai/README.md) with the model that you chose there. StatementProof needs no API key and no model of its own.

## Your folders

StatementProof needs no configuration file. It uses two folders of its own and creates them when they are missing.

| What | Where |
| --- | --- |
| Exported files | Where you choose at the first export. It suggests `~/StatementProof/exports`. |
| Database | `~/.local/share/statementproof`, or in the folder of the variable `XDG_DATA_HOME` |

Only you can read what it creates. Statements stay where they are, and none of them is changed.

A permission counts for the folder and everything in it, and is remembered. This command lists the folders you permitted and shows where the exports go. Add `--forget` and the path of a folder to take a permission back.

```sh
statementproof folders
```

Write a [configuration file](../settings/README.md) when you want another place for the database or another export format.

Running `setup` again changes no statement and no database. When others can read a folder from your configuration file, `setup` leaves it as it is, and every run says so.

## Update

```sh
brew upgrade statementproof
```

Without Homebrew, run the line that installed it again. With Cargo, add `--force`. An update can change the database, and an older version cannot open it afterwards. So copy the database folder first.

## Check where a download comes from

GitHub signs every file of a release when it is built from this repository. With the [GitHub CLI](https://cli.github.com/), you can check that for a file you downloaded.

```sh
gh attestation verify statementproof-aarch64-apple-darwin.tar.gz --repo Lavantech/StatementProof
```

## When something does not work

**Homebrew says that the Command Line Tools are too old.** Homebrew then installs nothing until macOS has updated them. Do that, or use the line without Homebrew, which does not need them.

**The program does not start.** Run `statementproof mcp` in a terminal. It names the folder or setting that is wrong.

**The folder cannot be read.** macOS protects some folders, such as Downloads, Documents and Desktop. Open System Settings, then **Privacy & Security** and **Files and Folders**, and allow the program in which your assistant runs, such as your terminal.

**The assistant still starts an old copy.** Claude Code keeps the first connection it was given, and `setup` says that it already exists. Run `claude mcp remove --scope user statementproof` and then `statementproof setup`.

**No form opens.** The assistant has to support forms, which the protocol calls elicitation. [Not every assistant does](../questions/README.md#an-assistant-without-forms).

**The assistant ends an export too early.** An export takes as long as you need for the form. Raise the time limit of your assistant for this server.
