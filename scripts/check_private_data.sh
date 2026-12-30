#!/bin/sh
set -eu
CDPATH= cd -P "$(dirname "$0")/.."

if [ "$#" -eq 0 ]; then
    git ls-files -z | xargs -0 sh "$0"
    exit
fi

failed=0

private=$(printf '%s\n' "$@" | grep -Ei -f scripts/private_files.txt || true)
if [ -n "$private" ]; then
    printf 'error: these files could be statements, exports, databases or keys\n%s\n' "$private" >&2
    echo 'Take them out with: git rm --cached <file>' >&2
    failed=1
fi

cards=$(
    LC_ALL=C awk '
        function passes_check_digit(number, position, digit, sum) {
            for (position = length(number); position > 0; position--) {
                digit = substr(number, position, 1)
                if ((length(number) - position) % 2 == 1) digit = digit < 5 ? digit * 2 : digit * 2 - 9
                sum += digit
            }
            return sum % 10 == 0
        }
        function is_from_a_card(number) {
            return length(number) == 16 && number ~ /^(4|5[1-5]|2[2-7]|6)/ || length(number) == 15 && number ~ /^3[47]/
        }
        function holds_a_card(digits, groups, count, first, last, number) {
            count = split(digits, groups, /[ -]+/)
            for (first = 1; first <= count; first++) {
                number = ""
                for (last = first; last <= count && length(number) < 16; last++) {
                    number = number groups[last]
                    if (is_from_a_card(number) && passes_check_digit(number)) return 1
                }
            }
            return 0
        }
        {
            rest = " " $0 " "
            while (match(rest, /[^A-Za-z0-9_.][0-9][0-9 -]*[0-9][^A-Za-z0-9_]/)) {
                if (holds_a_card(substr(rest, RSTART + 1, RLENGTH - 2))) {
                    print FILENAME ":" FNR
                    next
                }
                rest = substr(rest, RSTART + RLENGTH - 1)
            }
        }
    ' "$@"
)
if [ -n "$cards" ]; then
    printf 'error: these lines hold a number that could be a real card\n%s\n' "$cards" >&2
    echo 'In made-up data, start the number with 0 or 1.' >&2
    failed=1
fi

exit "$failed"
