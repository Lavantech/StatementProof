#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

image=zricethezav/gitleaks:v8.30.1
private_files='\.(csv|ofx|qfx|qif|pdf|xlsx?|zip|jsonl|png|jpe?g|sqlite[^/]*|db|log|key|pem|env)$'

if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    echo 'error: this checkout lacks the full history. Run: git fetch --unshallow' >&2
    exit 1
fi

added=$(git log --all --diff-filter=A --name-only --format= | sort -u)
found=$(printf '%s\n' "$added" | grep -Ei "$private_files" || true)
if [ -n "$found" ]; then
    printf 'error: the history holds files that could be statements, databases or keys\n%s\n' "$found" >&2
    exit 1
fi

if ! docker version >/dev/null 2>&1; then
    echo 'error: this check needs a running Docker' >&2
    exit 1
fi

docker run --rm --network none --volume "$PWD:/repository:ro" "$image" \
    git --no-banner --redact --verbose /repository
echo 'No secrets and no private files in the history.'
