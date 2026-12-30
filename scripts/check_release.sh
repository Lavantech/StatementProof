#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

fail() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

section() {
    awk -v heading="$1" '
        /^## / { is_inside = index($0, heading) == 1; next }
        /^\[[^]]*\]: / { is_inside = 0 }
        is_inside { print }
    ' CHANGELOG.md
}

if [ $# -eq 0 ]; then
    notes=$(section '## [Unreleased]')
    [ -n "$notes" ] || fail 'CHANGELOG.md has nothing under Unreleased'
    printf '%s\n' "$notes"
    exit
fi

tag=$1
version=${tag#v}
number='(0|[1-9][0-9]*)'
printf '%s\n' "$tag" | grep -Eqx "v$number\.$number\.$number(-rc\.[1-9][0-9]*)?" ||
    fail "$tag is not a version tag such as v0.1.0 or v0.1.0-rc.1"

written=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
[ "$written" = "$version" ] ||
    fail "Cargo.toml has the version $written, not $version"

grep -Eq "^## \[$(printf '%s' "$version" | sed 's/\./\\./g')\] - [0-9]{4}-[0-9]{2}-[0-9]{2}\$" CHANGELOG.md ||
    fail "CHANGELOG.md has no heading with $version and a date, such as [$version] - $(date +%F)"
notes=$(section "## [$version]")
[ -n "$notes" ] || fail "CHANGELOG.md says nothing about $version"

git merge-base --is-ancestor HEAD origin/main ||
    fail 'this revision is not on the main branch of the repository'

if git rev-parse --quiet --verify "refs/tags/$tag" >/dev/null; then
    [ "$(git cat-file -t "refs/tags/$tag")" = tag ] ||
        fail "$tag has no message. Create it with: git tag --annotate"
    [ "$(git rev-parse "$tag^{commit}")" = "$(git rev-parse HEAD)" ] ||
        fail "$tag names another revision. A tag never moves, so choose the next version"
fi

printf '%s\n' "$notes"
