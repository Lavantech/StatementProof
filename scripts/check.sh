#!/bin/sh
# Shared development and CI checks for macOS and Linux.
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

cargo fmt --all -- --check
cargo build --workspace --locked
cargo test --workspace --locked
RUSTDOCFLAGS="${RUSTDOCFLAGS:+$RUSTDOCFLAGS }-D warnings" cargo doc --workspace --no-deps --locked
