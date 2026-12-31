#!/bin/sh
set -eu
target=$1
folder=$(CDPATH= cd -P "$2" && pwd)
CDPATH= cd -P "$(dirname "$0")/.."

version=0.9.0

if ! cargo about --version >/dev/null 2>&1; then
    echo "error: cargo-about is missing. Run: cargo install --locked --features cli cargo-about@$version" >&2
    exit 1
fi

cargo about generate --locked --fail --target "$target" --config about.toml \
    --manifest-path crates/program/Cargo.toml --output-file "$folder/LIBRARIES.txt" \
    scripts/library_licenses.hbs

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo metadata --locked --format-version 1 --filter-platform "$target" >"$work/libraries"
jq --raw-output '.packages[] | select(.source) | .manifest_path' "$work/libraries" >"$work/manifests"
while IFS= read -r manifest; do
    find "${manifest%/*}" -maxdepth 1 -type f \
        \( -iname 'NOTICE*' -o -iname 'COPYRIGHT*' -o -iname '*THIRD-PARTY*' \)
done <"$work/manifests" >"$work/notices"
[ -s "$work/notices" ] || {
    echo 'error: no library has a notice, so the search for them is broken' >&2
    exit 1
}
sort "$work/notices" | while IFS= read -r notice; do
    printf '\n================================================================================\n'
    printf '%s/%s\n' "$(basename "$(dirname "$notice")")" "$(basename "$notice")"
    printf -- '--------------------------------------------------------------------------------\n\n'
    cat "$notice"
done >>"$folder/LIBRARIES.txt"

cp LICENSE-MIT LICENSE-APACHE "$folder"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$folder/RUST-STANDARD-LIBRARY.html"
