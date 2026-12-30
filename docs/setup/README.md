# Setup

StatementProof runs on your computer. Your assistant starts it and talks to it over standard input and output, so it opens no network port. To reach it from other devices, set up a [home server](../homelab/README.md) instead.

## Install and connect

1. Install the program with [Homebrew](https://brew.sh/), on macOS or Linux. `--HEAD` builds the newest version from its source, because there is no release yet. The full name tells Homebrew that you trust this formula. The build takes a few minutes.

   ```sh
   brew tap lavantech/statementproof https://github.com/Lavantech/StatementProof
   brew install --HEAD lavantech/statementproof/statementproof
   ```

2. Choose the [AI model](#choose-a-model) that reads your statements. Then create the folders and the configuration file, and connect Claude Code if it is installed. This is the command for a cloud model.

   ```sh
   statementproof setup --cloud-model claude-opus-5-6 --provider anthropic --key-file ~/Private/ai-key
   ```

3. For another assistant, copy the settings that `setup` prints into its MCP settings.
4. Put your PDF statements into the folder that `setup` names, and ask your assistant to export them.

## Choose a model

StatementProof needs a model to read the transactions from a PDF. The [AI guide](../ai/README.md) explains what each choice sends and how to test a model with made-up statements.

| You want | Options for `setup` |
| --- | --- |
| A cloud model, with names, merchants and amounts [hidden](../ai/README.md#what-a-cloud-model-sees) | `--cloud-model NAME --provider anthropic --key-file FILE`, or `--provider openai`. Create the API key at the provider and save it alone in that file, where your assistant cannot read it. |
| A model on your own computer, so that nothing leaves it | `--local-model NAME`, with the name of a model that you downloaded with [Ollama](https://ollama.com/) |
| To decide later | None. `setup` creates everything else and tells you that a model is missing. |

The options work only while there is no configuration file yet. Later, change the model [in that file](../ai/README.md#choose-a-model).

## Install without Homebrew

Install [Rust](https://rustup.rs/) and build the program with Cargo. Then continue with step 2.

```sh
cargo install --locked --git https://github.com/Lavantech/StatementProof statementproof-program
```

## What `setup` creates

| What | Where | Option to choose another place |
| --- | --- | --- |
| Folder for your statements | `~/StatementProof/statements` | `--statements` |
| Folder for exported files | `~/StatementProof/exports` | `--exports` |
| Folder for the database | `~/.local/share/statementproof/personal` | `--state` |
| Configuration file | `~/.config/statementproof/config.toml` | `--config` |

Only you can read what `setup` creates. When others can read a folder that existed before, `setup` leaves it as it is, and every run says so. None of the folders may contain another, and your assistant should not be able to read any of them. The variables `XDG_CONFIG_HOME` and `XDG_DATA_HOME` move the last two places.

Running `setup` again never changes a configuration, a statement or a database. `--skip-claude-code` leaves Claude Code alone. The [settings](../settings/README.md) explain what you can change in the configuration file.

## Update

```sh
brew upgrade --fetch-HEAD statementproof
```

With Cargo, run the install command again with `--force`. An update can change the database, and an older version cannot open it afterwards. So copy the database folder first.

## When something does not work

**The program does not start.** Run `statementproof mcp` in a terminal. It names the folder, workspace or setting that is wrong.

**No form opens.** The assistant has to support forms, which the protocol calls elicitation. [Not every assistant does](../questions/README.md#an-assistant-without-forms).

**The assistant ends an export too early.** An export takes as long as you need for the form. Raise the time limit of your assistant for this server.
