#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

base="${1:-main}"
jobs="${JOBS:-2}"
part="${PART:-0/1}"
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
start=$(git merge-base "$base" HEAD)
git diff "$start" -- 'crates/*/src/*.rs' >"$work/changes.diff"
crates=$(git diff --name-only --diff-filter=d "$start" -- 'crates/*/src/*.rs' | cut -d/ -f2 | sort -u)
if [ -z "$crates" ]; then
    echo "No Rust code changed since $base."
    exit 0
fi

tests_of() {
    for program in "crates/$2/tests/"*_tests; do
        printf '%s ' "$1--test=$(basename "$program")"
    done
}

build_tests_again_with_the_paths_of() {
    touch "$1"/crates/*/tests/*_tests/main.rs
}

break_code() {
    result=0
    cd "$1"
    for crate in $crates; do
        cargo mutants --in-place --in-diff "$work/changes.diff" --package "statementproof-$crate" \
            --shard "$2" --sharding round-robin --output "$1.$crate" \
            --baseline skip --timeout 180 --colors never \
            --test-workspace true $(tests_of --cargo-arg= "$crate") || result=$?
    done
    return "$result"
}

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/broken-code}"
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
home_for_broken_code="$work/home"
mkdir "$home_for_broken_code"
cargo test --workspace --locked --no-run $(for crate in $crates; do tests_of "" "$crate"; done)

workers=
job=0
while [ "$job" -lt "$jobs" ]; do
    copy="$work/$job"
    mkdir "$copy"
    git ls-files -z | tar --null -T - -cf - | tar -xpf - -C "$copy"
    cp -Rpc "$CARGO_TARGET_DIR" "$copy/target" 2>/dev/null || cp -Rp "$CARGO_TARGET_DIR/." "$copy/target"
    build_tests_again_with_the_paths_of "$copy"
    HOME="$home_for_broken_code" CARGO_TARGET_DIR="$copy/target" break_code "$copy" "$((${part%/*} * jobs + job))/$((${part#*/} * jobs))" &
    workers="$workers $!"
    job=$((job + 1))
done

status=0
for worker in $workers; do
    wait "$worker" || status=$?
done
if [ "$status" -ne 0 ]; then
    echo 'error: each MISSED line is a way to break the new code that no test in its crate notices.' >&2
    echo 'Add a test that fails for it, or delete the code if it does nothing.' >&2
fi
exit "$status"
