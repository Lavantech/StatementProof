#!/bin/sh
set -eu

is_signed_off() {
    git interpret-trailers --parse --no-divider | grep -q '^Signed-off-by: .* <.*@.*>$'
}

if [ "$1" = --message ]; then
    is_signed_off <"$2" && exit
    echo 'error: this commit has no sign-off. Commit again with: git commit --signoff' >&2
    exit 1
fi

unsigned=$(
    git rev-list --no-merges "$1..HEAD" | while read -r commit; do
        git show --no-patch --format=%B "$commit" | is_signed_off ||
            git show --no-patch --format='%h %s' "$commit"
    done
)
if [ -n "$unsigned" ]; then
    printf 'error: these commits have no sign-off\n%s\nAdd it with: git rebase --signoff %s\n' "$unsigned" "$1" >&2
    exit 1
fi
