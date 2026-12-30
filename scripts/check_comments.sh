#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

rust_comment='(^|[^:])//|//([[:space:]/!]|$)|/\*([^.]|$)|\[doc[[:space:]]*='
hash_comment='(^|[[:space:]])#'
sql_comment='--|/\*'
css_comment='/\*'
nix_comment="$hash_comment|/\*"
shebang='^[^:]*:1:#!/'
exception='^[^:]*:[0-9]*:[[:space:]]*(//|#|--|/\*) !!! COMMENT EXCEPTION: [^[:space:]]'

search() {
    status=0
    git grep --untracked -nIE -e "$@" || status=$?
    [ "$status" -le 1 ]
}

comments=$(
    search "$rust_comment" -- '*.rs' '*.json' &&
        search "$hash_comment" -- '*.sh' '*.rb' '*.toml' '*.yml' '*.yaml' '*.envrc' '*.gitignore' '*.gitattributes' '*.dockerignore' '*Dockerfile' &&
        search "$sql_comment" -- '*.sql' &&
        search "$css_comment" -- '*.css' &&
        search "$nix_comment" -- '*.nix'
)
banned=$(printf '%s\n' "$comments" | sed -E -e "\,$shebang,d" -e "\,$exception,d")
exceptions=$(printf '%s\n' "$comments" | sed -nE "\,$exception,p")

if [ -n "$exceptions" ]; then
    printf '\n!!!!!!!!!! COMMENT EXCEPTIONS !!!!!!!!!!\n%s\n!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!\n\n' "$exceptions" >&2
    if [ "${GITHUB_ACTIONS:-}" = true ]; then
        printf '%s\n' "$exceptions" | while IFS=: read -r file line text; do
            printf '::warning file=%s,line=%s,title=Comment exception::%s\n' "$file" "$line" "$text"
        done
    fi
fi

if [ -n "$banned" ]; then
    printf 'error: comments are banned\n%s\n\n' "$banned" >&2
    echo 'Say it with a name, a type or a test, or move it to docs/.' >&2
    echo 'If the code is unsafe to change without the comment, put it on its own line as:' >&2
    echo '"// !!! COMMENT EXCEPTION: <reason>" in Rust, or the same after "#", "--" or "/*" elsewhere.' >&2
    exit 1
fi
