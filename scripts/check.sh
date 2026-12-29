#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

export CARGO_BUILD_WARNINGS=deny

cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
RUSTDOCFLAGS="${RUSTDOCFLAGS:+$RUSTDOCFLAGS }-D warnings" cargo doc --workspace --no-deps --locked
sh scripts/check_comments.sh
