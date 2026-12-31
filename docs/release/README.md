# Releasing StatementProof

**There is no release yet.** The conditions marked as open are missing.

## What has to be true before a release

| Condition | How to check it | State |
| --- | --- | --- |
| A license is chosen and the contribution terms apply | [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), with the terms in [Contributing](../../CONTRIBUTING.md#contribution-terms) | Done |
| The security review is complete | Every finding [below](#security-review) is resolved | Done |
| A flaw can be reported in private | The **Security** tab offers **Report a vulnerability** | Done |
| No secrets or financial data in the repository or its history | `sh scripts/check_for_secrets.sh`, and a person looks through the changes since the last release | Done for this revision |
| The licenses of all dependencies fit, and none has a known flaw | `sh scripts/check_dependencies.sh` | Done, and repeated by CI |
| Real statements are read correctly | [Acceptance run](#acceptance-run-with-real-statements) | Open. The run has to be repeated since the assistant reads every PDF. |
| All tests pass on macOS, Linux and in Docker | CI of the revision to release | Done, and repeated by CI |
| The owner approves the release | A comment on the release issue names the exact revision | Open |

## Settings of the public repository

The repository is public, and so is its whole history, with every issue and every pull request. None of it can be taken back, because others may have copied it.

- **Private vulnerability reporting** is on.
- **`main` is protected.** A change needs a pull request with passing checks, and only the owner can merge it. When a job gets a new name in `ci.yml`, change it in the rule for `main` as well. Otherwise GitHub waits forever for the old name.

## Acceptance run with real statements

Synthetic statements cannot show that StatementProof reads what a bank really sends. This run does. It never happens in CI, and it refuses a folder inside the repository.

1. Put PDF statements into a folder outside the repository.
2. Install Claude Code and sign in. Its model gets the pages of these real statements with [names and amounts hidden](../ai/README.md#what-the-assistant-sees-of-a-page).
3. Run this command with the full path of the folder and the name of the model.

```sh
STATEMENTPROOF_ACCEPTANCE_FOLDER=/Users/you/Statements \
STATEMENTPROOF_ACCEPTANCE_MODEL=opus \
    cargo test --package statementproof-program --test acceptance_tests -- --ignored --nocapture
```

The run passes when every statement is recorded without a question and exported once, and a second export writes nothing. A statement that needs an answer from the owner, for example because its PDF does not name the currency, fails the run and is named by its reason codes.

The output shows what the assistant says, counts and reason codes, never a merchant, an amount or a file name. The database and the exports go to a temporary folder that is deleted at the end. When the run stops early, delete that folder yourself.

Compare one exported file with its statement by eye. The program cannot notice a mistake that its own checks share.

## Versions and tags

A version has three numbers, as in [Semantic Versioning](https://semver.org/). StatementProof has no version 1 yet, so for now they mean this.

| Number | Grows when | Example |
| --- | --- | --- |
| First | Stays 0 until the owner decides that nothing below will change without a good reason | |
| Second | You have to do something, or something you use works differently: a setting, a command, a tool of the assistant, the database or an exported file. New features count too. | 0.1.0 to 0.2.0 |
| Third | Only mistakes were fixed | 0.2.0 to 0.2.1 |

- A tag is `v` and the version in `Cargo.toml`, such as `v0.2.0`. A candidate for testing has the version `0.2.0-rc.1` and the tag `v0.2.0-rc.1`.
- A tag has a message and never moves. When a release is broken, say so in its notes and publish the next version.
- Every pull request that a user notices adds a line under **Unreleased** in the [changelog](../../CHANGELOG.md).

## Publishing a release

A release contains the program for macOS and Linux, each for Arm and for Intel or AMD, the installer and a file with their checksums. Every archive holds the license texts of the libraries inside. GitHub signs that the files were built from this repository. There is no ready-made image, so a server [builds it](../homelab/README.md).

1. Check every condition in the table above, on the exact revision to release.
2. In one pull request, set `version` under `[workspace.package]` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, and give the text under **Unreleased** in the changelog a heading with the version and the date, such as `## [0.2.0] - 2027-01-31`.
3. Try the update from the previous release on a copy of a state folder. A database migration cannot be undone.
4. After the merge, check that everything fits together and create the tag.

   ```sh
   git switch main && git pull
   sh scripts/check_release.sh v0.2.0
   git tag --annotate v0.2.0 --message "StatementProof 0.2.0"
   git push origin v0.2.0
   ```

5. The workflow **Release** checks the tag again, runs every test and builds the programs. It installs each one like a new user and exports a statement with it, and installs it with Homebrew too. Then it creates a draft with the files and the text of the changelog. Read the draft and publish it.
6. Let Homebrew install the new version. Write its formula and open a pull request with it.

   ```sh
   mkdir -p Formula
   curl -fsSL https://github.com/Lavantech/StatementProof/releases/download/v0.2.0/SHA256SUMS |
       sh scripts/write_homebrew_formula.sh 0.2.0 >Formula/statementproof.rb
   ```

7. Follow the [setup](../setup/README.md) and the home server guide on a clean computer, starting from the release.
8. After the first release, remove what this page, the [README](../../README.md) and the [setup](../setup/README.md) say about a time without one.

A release candidate is never the newest release, so the installer needs its address.

```sh
STATEMENTPROOF_RELEASE=https://github.com/Lavantech/StatementProof/releases/download/v0.2.0-rc.1 \
    sh scripts/install.sh
```

Run the workflow by hand on `main` to try everything except the draft. It then uses the text under **Unreleased**.

## Releasing the fix for a flaw

1. Confirm the report with synthetic data and answer the person who sent it.
2. Prepare the fix and a test in the private advisory on GitHub, not in a public branch.
3. Publish the release first and the advisory right after it. The advisory names the affected versions, the effect, and what to do when an update has to wait.
4. When data could have leaked, say exactly which data and how to find out.
5. Add the finding to the table below.

## Security review

A reviewer who had not written the code read all of it, looking for ways that a hostile file, a web page, an assistant or a person in the network could cause harm. A second reviewer then tried to get around the fixes, and found gaps that are included here. Both worked with made-up data. The reviewers were AI models, not people, so a review by a person would still add something. The review page they also checked is gone, with its password and sign-in. A third reviewer checked the forms that replaced it, the tool that passes on answers, and `statementproof setup`. Since then the assistant reads the pages itself, so the parts that connected to an AI model are gone too.

| Finding | Resolution |
| --- | --- |
| A small PDF could keep the reader busy for hours or use gigabytes of memory. It named the same large part, drawing, note or font again and again, or spread the work over many pages. | The reader adds up everything that all pages draw, their notes and form fields, and their fonts, before it reads any text. It stops at the limits listed under [reading a PDF](../../SECURITY.md#reading-a-pdf). |
| A CSV of 20 MB with millions of tiny rows used 3 GB of memory, and one with a very wide header took many minutes. | StatementProof does not read CSV files any more. |
| On a home server that runs for months, old transactions were never forgotten. Exporting everything again postponed it. | StatementProof also forgets each time it processes statements, and counts the days from the first export of each transaction. |
| Parts of an account number that look like a year, a date or single digits were sent to the AI. | A year is sent only next to the name of a month, a date only when it is possible, and a small number only when it stands alone. |
| A database or an export that others could read, for example after a restore, stayed that way. | StatementProof makes the file private again when it uses it. |
| An error inside a library could print text of a statement to the log. | An internal error prints only its place in the code. |
| A statement that was answered while an earlier job still ran could be missing from the result of the export, without a word. | Every export processes all statements again, with the latest answers. |
| A file name could hide characters that nobody sees, such as Unicode tags. With `may_pass_answers`, they reached the assistant's model and could carry instructions. | Every character without a visible form becomes a space. Names stand in quotes, and the model is told that they are never instructions. |
| A small PDF with thousands of different balances or account numbers made a form of hundreds of kilobytes. | A form shows the first ten values and how many more there are. |
| With `may_pass_answers`, answers to questions that nobody asked were saved, such as which way round the amounts are. Their size had no limit. | Only answers to questions that this program asked are read. One of more than 20,000 bytes is refused. |
| A description with an amount and many spaces could hide the real amount beside it. | The amount stands before the description. The description is in quotes, and several spaces become one. |
| `setup` said that only the owner can read the folders, also when they existed before and others could read them. | Every run of `setup` names such a folder and the command that makes it private. It does not change it. |
| With `may_pass_answers`, an assistant could read the same PDF again without a limit, which costs money. | A PDF is read again three times at most until the program restarts. |

These limits remain. [Security](../../SECURITY.md) explains them.

- The program has no limit on slow or many connections. The private network or reverse proxy in front of it has to provide one.
- A name from a file can hold a character that looks like a quotation mark and is none, such as a double prime.
- With `may_pass_answers`, visible text in a file name can still try to give the assistant instructions.
- The images that build and run StatementProof follow a major version, so a later build can use newer ones. The tools are pinned by version. Neither is pinned by content.
