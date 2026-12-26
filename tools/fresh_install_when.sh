#!/bin/sh
# Says whether the check of a fresh install has to build now: sh tools/fresh_install_when.sh <main's commit> <path>...
# Reads EVENT, DRAFT, TITLE and DONE (true: this check succeeded on this commit before). Prints "build" or "nothing". On a draft it FAILS on purpose: the merge robot lets a
# skipped check pass and stops for a failed one, so a pull request that leaves draft can't be merged before this check
# has really run on its last commit. Taking the draft mark away starts it.
set -eu
[ "$EVENT" = pull_request ] || {
    echo build
    exit 0
}
[ "${DONE:-}" != true ] || {
    echo nothing
    exit 0
}
here=$(dirname "$0")
own=0
sh "$here/own_changes.sh" "$@" || own=$?
[ "$own" -ne 1 ] || {
    echo nothing
    exit 0
} # 2, could not tell: then it runs
draft="${DRAFT:-false}"
# The same words as the merge robot has.
case "$(printf '%s' "${TITLE:-}" | tr '[:upper:]' '[:lower:]' | sed 's/^[[:space:]]*//')" in
wip:* | "[wip]"* | draft:* | "[draft]"*) draft=true ;;
esac
if [ "$draft" = true ]; then
    echo "Not run yet, and that is no fault: this pull request is still a draft. The check runs when it leaves draft." >&2
    exit 1
fi
echo build
