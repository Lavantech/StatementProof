#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

base="${1:-main}"
version=27.1.0

if ! cargo mutants --version >/dev/null 2>&1; then
    echo "error: cargo-mutants is missing. Run: cargo install --locked cargo-mutants@$version" >&2
    exit 1
fi

untracked=$(git ls-files --others --exclude-standard -- '*.rs')
if [ -n "$untracked" ]; then
    printf 'error: Git does not know these files, so this check would skip them. Run: git add --intent-to-add .\n%s\n' "$untracked" >&2
    exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git diff "$(git merge-base "$base" HEAD)" -- '*.rs' >"$work/changes.diff"
if [ ! -s "$work/changes.diff" ]; then
    echo "No Rust code changed since $base."
    exit 0
fi

status=0
cargo mutants --in-diff "$work/changes.diff" --output "$work" \
    --jobs "${JOBS:-2}" --shard "${PART:-0/1}" --sharding round-robin --baseline skip --timeout 180 --colors never || status=$?
if [ "$status" -ne 0 ]; then
    echo 'error: each MISSED line is a way to break the new code that no test in its crate notices.' >&2
    echo 'Add a test that fails for it, or delete the code if it does nothing.' >&2
fi
exit "$status"
