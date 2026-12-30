#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

version=$(sed -n 's/.*with gitleaks \(v[0-9.]*\)".*/\1/p' prek.toml)
image=zricethezav/gitleaks:${version:?prek.toml does not name the version of gitleaks}

if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
    echo 'error: this checkout lacks the full history. Run: git fetch --unshallow' >&2
    exit 1
fi

added=$(git log --all -m --no-renames --diff-filter=A --name-only --format= -z | tr '\000\n' '\n?')
found=$(printf '%s\n' "$added" | sort -u | grep -Ei -f scripts/private_files.txt || true)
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
