#!/bin/sh
# Does this commit bring changes of its own to these paths? sh tools/own_changes.sh <main's commit> <path>...
# Forgejo's own `paths:` looks at what one push brought, so merging main into a pull request starts a check for the
# changes of others, and a push that leaves the paths alone starts none. This looks at the whole pull request instead:
# everything since it left main. Exit 0: yes. Exit 1: no. Exit 2: could not tell.
set -u
main="$1"
shift
from=$(git merge-base "$main" HEAD) || exit 2
git diff --quiet "$from" HEAD -- "$@"
case $? in
0) exit 1 ;;
1) exit 0 ;;
*) exit 2 ;;
esac
