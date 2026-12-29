#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

version=0.22.3

if ! cargo deny --version >/dev/null 2>&1; then
    echo "error: cargo-deny is missing. Run: cargo install --locked cargo-deny@$version" >&2
    exit 1
fi

cargo deny --locked check
