#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

image=zricethezav/gitleaks:v8.30.1
private_files='\.(csv|ofx|qfx|qif|pdf|xlsx?|zip|tar|t?gz|jsonl|png|jpe?g|sqlite[^/]*|db|log|key|pem|env)$'

if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    echo 'error: this checkout lacks the full history. Run: git fetch --unshallow' >&2
    exit 1
fi

added=$(git log --all -m --no-renames --diff-filter=A --name-only --format= -z | tr '\000\n' '\n?')
found=$(printf '%s\n' "$added" | sort -u | grep -Ei "$private_files" || true)
if [ -n "$found" ]; then
    printf 'error: the history holds files that could be statements, databases or keys\n%s\n' "$found" >&2
    exit 1
fi

if ! docker version >/dev/null 2>&1; then
    echo 'error: this check needs a running Docker' >&2
    exit 1
fi

history=$(git rev-parse --path-format=absolute --git-common-dir)
report=$(
    docker run --rm --network none --volume "$history:/history:ro" "$image" \
        git --no-banner --no-color --redact --verbose --log-opts='--all -m --no-renames' /history 2>&1
) || {
    printf '%s\nerror: the history holds a secret, or it could not be searched\n' "$report" >&2
    exit 1
}
printf '%s\n' "$report"
if ! printf '%s\n' "$report" | grep -Eq '[1-9][0-9]* commits scanned'; then
    echo 'error: no commit was searched' >&2
    exit 1
fi
echo 'No secrets and no private files in the history.'
