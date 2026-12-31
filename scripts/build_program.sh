#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

target=${1:-$(rustc --print host-tuple)}
built=${CARGO_TARGET_DIR:-$PWD/target}
programs=$built/programs

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/licenses"
sh scripts/write_licenses.sh "$target" "$work/licenses"
cargo build --locked --release --package statementproof-program --target "$target"
cp "$built/$target/release/statementproof" "$work"

mkdir -p "$programs"
COPYFILE_DISABLE=1 tar -czf "$programs/statementproof-$target.tar.gz" -C "$work" licenses statementproof
cd "$programs"
shasum -a 256 statementproof-*.tar.gz >SHA256SUMS
cat SHA256SUMS
