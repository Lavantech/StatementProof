#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

is_compiled() {
    folder=$(dirname "$1")
    name=$(basename "$1" .rs)
    case $folder/$name in
    */main | */lib | crates/*/tests/"$name") return 0 ;;
    */mod)
        name=$(basename "$folder")
        folder=$(dirname "$folder")
        ;;
    esac
    cat "$folder/main.rs" "$folder/lib.rs" "$folder/mod.rs" "$folder.rs" 2>/dev/null |
        grep -qE "^(pub(\([a-z]+\))? )?mod $name;" ||
        git grep --untracked -qE "path = \"([^\"]*/)?$name(/mod)?\.rs\"" -- '*.rs'
}

forgotten=$(
    git ls-files --cached --others --exclude-standard -- '*.rs' | while read -r file; do
        [ ! -e "$file" ] || is_compiled "$file" || echo "$file"
    done
)
if [ -n "$forgotten" ]; then
    printf 'error: Rust never compiles these files, so their code and tests do nothing\n%s\n' "$forgotten" >&2
    echo 'Add a "mod" line for each one, or delete it.' >&2
    exit 1
fi
