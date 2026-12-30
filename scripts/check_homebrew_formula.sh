#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

if [ "${CI:-}" != true ]; then
    echo 'This check installs Rust and StatementProof with Homebrew. Run it with CI=true to allow that.' >&2
    exit 1
fi

tap=lavantech/statementproof
formula=$tap/statementproof
published='https://github.com/Lavantech/StatementProof.git", branch: "main"'

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git clone --quiet --no-local . "$work/tap"
cd "$work/tap"
git switch --quiet --create tested
sed "s|$published|file://$work/tap\", using: :git, branch: \"tested\"|" Formula/statementproof.rb >"$work/formula"
if cmp -s "$work/formula" Formula/statementproof.rb; then
    echo 'error: the formula no longer names the main branch of the repository' >&2
    exit 1
fi

brew update --quiet
brew tap "$tap" "$work/tap"
tapped="$(brew --repository "$tap")/Formula/statementproof.rb"
cp "$work/formula" "$tapped"
brew install --HEAD "$formula"
brew test --HEAD "$formula"
cp Formula/statementproof.rb "$tapped"
brew audit --strict --formula "$formula"
