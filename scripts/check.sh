#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

export CARGO_BUILD_WARNINGS=deny

cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo build --workspace --locked
for file in tests/*.rs; do
    if ! grep -qF "path = \"${file#tests/}\"" tests/Cargo.toml; then
        echo "error: $file never runs. Add a [[test]] entry for it in tests/Cargo.toml" >&2
        exit 1
    fi
done
cargo test --workspace --locked --no-fail-fast
RUSTDOCFLAGS="${RUSTDOCFLAGS:+$RUSTDOCFLAGS }-D warnings" cargo doc --workspace --no-deps --locked
sh scripts/check_comments.sh
