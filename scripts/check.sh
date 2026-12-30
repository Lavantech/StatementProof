#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

export CARGO_BUILD_WARNINGS=deny

sh scripts/check_comments.sh
sh scripts/check_every_rust_file_is_compiled.sh
cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo test --workspace --all-targets --locked --no-fail-fast
