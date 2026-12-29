# Releasing SyncEngine

**There is no release yet.** The owner has to choose a license, make the repository public and approve the release. Everything else on this page is ready.

## What has to be true before a release

| Condition | How to check it | State |
| --- | --- | --- |
| A license is chosen and the contribution terms apply | `LICENSE` exists, and [Contributing](../../CONTRIBUTING.md#contribution-terms) no longer calls the terms a draft | Open, the owner decides |
| The security review is complete | Every finding [below](#security-review) is resolved | Done for this revision |
| A flaw can be reported in private | The **Security** tab offers **Report a vulnerability** | Open, a setting on GitHub |
| No secrets or financial data in the repository or its history | `sh scripts/check_for_secrets.sh`, and a person looks through the changes since the last release | Done for this revision |
| The licenses of all dependencies fit, and none has a known flaw | `sh scripts/check_dependencies.sh` | Done, and repeated by CI |
| Real statements are read correctly | [Acceptance run](#acceptance-run-with-real-statements) | Done with two CSV and PDF pairs from one bank |
| All tests pass on macOS, Linux and in Docker | CI of the revision to release | Done, and repeated by CI |
| The owner approves the release | A comment on the release issue names the exact revision | Open |

## Choosing a license

Every dependency allows any of these choices.

| License | What it means |
| --- | --- |
| MIT or Apache-2.0, at the user's choice | Recommended. Anyone can use, change and sell the code. Most Rust projects do this, Apache-2.0 adds a patent grant, and contributors know the terms. |
| MPL-2.0 | Changed files of SyncEngine have to be published. They can be part of a closed product. |
| AGPL-3.0 | A changed version that others can reach over a network has to be published in full. Some companies forbid its use. |

Once chosen, add the text as `LICENSE`, or as `LICENSE-MIT` and `LICENSE-APACHE`. Set `license` under `[workspace.package]` in `Cargo.toml` and inherit it in each crate. Then remove the draft notice from the contribution terms and the notice about a missing license from the README.

## Before the repository becomes public

Publishing the repository publishes its whole history. That includes the name and email address in every commit, every issue and every pull request. None of it can be taken back, because others may have copied it.

1. Decide whether the email address in the commits may be public. Replacing it means rewriting the history, which has to happen before publication.
2. Run `sh scripts/check_for_secrets.sh`. Read the issues and pull requests too, because the script only sees the repository.
3. Make the repository public.
4. In **Settings**, under **Advanced Security**, turn on **Private vulnerability reporting**.
5. Under **Rules**, protect `main` so that a change needs a pull request with passing checks.

## Acceptance run with real statements

Synthetic statements cannot show that SyncEngine reads what a bank really sends. This run does. It never happens in CI, and it refuses a folder inside the repository.

1. Put CSV files and their PDFs into a folder outside the repository.
2. Run this command with the full path of that folder.

```sh
SYNCENGINE_ACCEPTANCE_FOLDER=/Users/you/Statements \
    cargo test --package syncengine-program --test acceptance_tests -- --ignored --nocapture
```

The run passes when every statement with a CSV is recorded without a question, each transaction is exported once, and a second run changes nothing. A CSV without a PDF always needs the owner, so leave it out. A PDF without a CSV needs an AI model, so it is counted and not checked.

The output shows counts and reason codes, never a merchant, an amount or a file name. The database and the exports go to a temporary folder that is deleted at the end. When the run stops early, delete that folder yourself.

Compare one exported file with its statement by eye. The program cannot notice a mistake that its own checks share.

## Publishing a release

The first releases contain the source code only. Users [build the image](../homelab/README.md) on their own server. A ready-made program or image would also have to carry the license texts of more than 250 libraries and a signature.

1. Check every condition in the table above, on the exact revision to release.
2. Set `version` under `[workspace.package]` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, and merge that change. A change that breaks a configuration file, a tool or a database raises the second number while the first one is 0.
3. Try the update from the previous release on a copy of a workspace. A database migration cannot be undone.
4. Create a signed tag on the merged revision and push it, for example `git tag --sign v0.1.0 --message "SyncEngine 0.1.0"` and `git push origin v0.1.0`.
5. On GitHub, create a release from that tag. Say what changed, what the owner has to do before the update, and which known limits remain.
6. Follow the home server guide on a clean computer, starting from the tag.

A release is never replaced. When one is broken, say so in its notes and publish the next version.

## Releasing the fix for a flaw

1. Confirm the report with synthetic data and answer the person who sent it.
2. Prepare the fix and a test in the private advisory on GitHub, not in a public branch.
3. Publish the release first and the advisory right after it. The advisory names the affected versions, the effect, and what to do when an update has to wait.
4. When data could have leaked, say exactly which data and how to find out.
5. Add the finding to the table below.

## Security review

A reviewer who had not written the code read all of it, looking for ways that a hostile file, a web page, an assistant or a person in the network could cause harm. A second reviewer then tried to get around the fixes, and found gaps that are included here. Both worked with made-up data. The reviewers were AI models, not people, so a review by a person would still add something.

| Finding | Resolution |
| --- | --- |
| A wrong password was not counted when the browser closed the connection before the answer. An attacker could guess without a pause and use up the memory. | One password is checked at a time, and it counts whether or not anyone waits for the answer. |
| A small PDF could keep the reader busy for hours or use gigabytes of memory. It named the same large part, drawing, note or font again and again, or spread the work over many pages. | The reader adds up everything that all pages draw, their notes and form fields, and their fonts, before it reads any text. It stops at the limits listed under [reading a PDF](../../SECURITY.md#reading-a-pdf). |
| A CSV of 20 MB with millions of tiny rows used 3 GB of memory, and one with a very wide header took many minutes. | A CSV with more than 200,000 lines or 200 columns is refused before it is read. |
| On a home server that runs for months, old transactions were never forgotten. Exporting everything again postponed it. | SyncEngine also forgets at the start of each job, and counts the days from the first export of each transaction. |
| Parts of an account number that look like a year, a date or single digits were sent to a cloud model. | A year is sent only next to the name of a month, a date only when it is possible, and a small number only when it stands alone. |
| A database or an export that others could read, for example after a restore, stayed that way. | SyncEngine makes the file private again when it uses it. |
| An error inside a library could print text of a statement to the log. | An internal error prints only its place in the code. |
| A session ended 15 minutes after the sign-in, even in use. | It ends after 15 minutes without use, as documented. |

These limits remain. [Security](../../SECURITY.md) explains them.

- The program has no limit on slow or many connections. The private network or reverse proxy in front of it has to provide one.
- A local model whose name looks like one of a home network is trusted without looking up its address.
- The images that build and run SyncEngine follow a major version, so a later build can use newer ones. The tools are pinned by version. Neither is pinned by content.
