#!/bin/sh
set -eu
programs=$(CDPATH= cd -P "$1" && pwd)
CDPATH= cd -P "$(dirname "$0")/.."

if [ "${CI:-}" != true ]; then
    echo 'This check installs StatementProof with Homebrew. Run it with CI=true to allow that.' >&2
    exit 1
fi

tap=lavantech/statementproof
formula=$tap/statementproof
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/v$version"
cp "$programs"/statementproof-*.tar.gz "$work/v$version"
(cd "$work/v$version" && shasum -a 256 statementproof-*.tar.gz) |
    sh scripts/write_homebrew_formula.sh "$version" >"$work/formula"

brew update --quiet
brew tap-new --no-git "$tap"
installed=$(brew --repository "$tap")/Formula/statementproof.rb

sed "s|https://.*/releases/download/|file://$work/|" "$work/formula" >"$installed"
brew install "$formula"
brew test "$formula"

cp "$work/formula" "$installed"
brew audit --strict --formula "$formula"
