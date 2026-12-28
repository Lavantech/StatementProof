#!/bin/sh
# Shared development and CI checks for macOS and Linux.
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

# Fail on any Cargo or compiler warning, including a crate that does not
# inherit the workspace lints.
export CARGO_BUILD_WARNINGS=deny

cargo fmt --all -- --check
cargo build --workspace --locked
cargo test --workspace --locked
RUSTDOCFLAGS="${RUSTDOCFLAGS:+$RUSTDOCFLAGS }-D warnings" cargo doc --workspace --no-deps --locked
