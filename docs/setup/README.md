# Setup

StatementProof runs on your computer. Your assistant starts it and talks to it over standard input and output, so it opens no network port. To reach it from other devices, set up a [home server](../homelab/README.md) instead.

## Install and connect

1. Install the program with [Homebrew](https://brew.sh/), on macOS or Linux. `--HEAD` builds the newest version from its source, because there is no release yet. The full name tells Homebrew that you trust this formula. The build takes a few minutes.

   ```sh
   brew tap lavantech/statementproof https://github.com/Lavantech/StatementProof
   brew install --HEAD lavantech/statementproof/statementproof
   ```

2. Connect Claude Code, if it is installed.

   ```sh
   statementproof setup
   ```

3. For another assistant, copy the settings that `setup` prints into its MCP settings.
4. Start a new conversation and name the folder with your PDF statements.

   > Process all the statements in ~/Downloads/statements

   StatementProof asks you once whether it may read that folder. The files appear in `~/StatementProof/exports`.

Your assistant [reads the statements](../ai/README.md) with the model that you chose there. StatementProof needs no API key and no model of its own.

## Install without Homebrew

Install [Rust](https://rustup.rs/) and build the program with Cargo. Then continue with step 2.

```sh
cargo install --locked --git https://github.com/Lavantech/StatementProof statementproof-program
```

## Your folders

StatementProof needs no configuration file. It creates two folders on the first use.

| What | Where |
| --- | --- |
| Exported files | `~/StatementProof/exports` |
| Database | `~/.local/share/statementproof/personal`, or in the folder of the variable `XDG_DATA_HOME` |

Only you can read them. Statements stay where they are, and nothing in their folder is changed.

A permission counts for the folder and everything in it, and is remembered. This command lists the folders you permitted. Add `--forget` and the path of a folder to take a permission back.

```sh
statementproof folders
```

Write a [configuration file](../settings/README.md) when you want other places, several workspaces or another export format.

Running `setup` again changes no statement and no database. `--skip-claude-code` leaves Claude Code alone. When others can read a folder from your configuration file, `setup` leaves it as it is, and every run says so.

## Update

```sh
brew upgrade --fetch-HEAD statementproof
```

With Cargo, run the install command again with `--force`. An update can change the database, and an older version cannot open it afterwards. So copy the database folder first.

## When something does not work

**The program does not start.** Run `statementproof mcp` in a terminal. It names the folder, workspace or setting that is wrong.

**The folder cannot be read.** macOS protects some folders, such as Downloads, Documents and Desktop. Open System Settings, then **Privacy & Security** and **Files and Folders**, and allow the program in which your assistant runs, such as your terminal.

**No form opens.** The assistant has to support forms, which the protocol calls elicitation. [Not every assistant does](../questions/README.md#an-assistant-without-forms).

**The assistant ends an export too early.** An export takes as long as you need for the form. Raise the time limit of your assistant for this server.
