#!/bin/sh
set -eu

release=${STATEMENTPROOF_RELEASE:-https://github.com/Lavantech/StatementProof/releases/latest/download}
programs=$HOME/.local/bin
licenses=$HOME/.local/share/doc/statementproof

fail() {
    printf 'error: %s. Nothing was installed.\n' "$1" >&2
    exit 1
}

name_of_this_system() {
    case "$(uname -s) $(uname -m)" in
        'Darwin arm64') echo aarch64-apple-darwin ;;
        'Darwin x86_64') echo x86_64-apple-darwin ;;
        'Linux aarch64' | 'Linux arm64') echo aarch64-unknown-linux-musl ;;
        'Linux x86_64') echo x86_64-unknown-linux-musl ;;
        *) fail "there is no ready-made program for $(uname -s) on $(uname -m)" ;;
    esac
}

download() {
    curl --fail --silent --show-error --location --proto '=https,file' \
        --output "$1" "$release/$1" || fail "$release/$1 cannot be downloaded"
}

check() {
    grep " [ *]$1\$" SHA256SUMS >expected || fail "the release has no checksum for $1"
    if command -v sha256sum >/dev/null; then
        sha256sum -c expected >/dev/null
    elif command -v shasum >/dev/null; then
        shasum -a 256 -c expected >/dev/null
    else
        fail 'sha256sum and shasum are missing, so the download cannot be checked'
    fi || fail "$1 differs from its checksum"
}

main() {
    archive=statementproof-$(name_of_this_system).tar.gz
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    cd "$work"
    download SHA256SUMS
    download "$archive"
    check "$archive"
    tar -xzof "$archive"

    mkdir -p "$programs" "$licenses"
    cp licenses/* "$licenses"
    cp statementproof "$programs/.statementproof-new"
    mv -f "$programs/.statementproof-new" "$programs/statementproof"

    case ":$PATH:" in
        *":$programs:"*) command=statementproof ;;
        *) command='~/.local/bin/statementproof' ;;
    esac
    printf 'Installed %s\n\nNow connect your assistants:\n%s setup\n' \
        "$programs/statementproof" "$command"
}

main
