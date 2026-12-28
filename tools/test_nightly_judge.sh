#!/bin/sh
# Tests what tools/nightly/w2.sh says about a task's own copy (w2.sh --judge), without a server or a model.
# shellcheck disable=SC2016,SC2034 # the cases are run later, by eval
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@localhost GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@localhost
n=0
good='def two():
    return 2'
# case <the word> <what is tried> <commands, in the folder of the project; $copy is the task's copy>
case_() {
    n=$((n + 1))
    app=$root/$n/app
    copy=$app/.kompanion/worktrees/two-1
    mkdir -p "$app" "$root/$n/out"
    git -C "$app" init -q
    printf 'import unittest\nimport two\n\n\nclass T(unittest.TestCase):\n    def test_two(self):\n        self.assertEqual(two.two(), 2)\n' >"$app/test_two.py"
    echo '__pycache__/' >"$app/.gitignore"
    git -C "$app" add -A
    git -C "$app" commit -qm start
    echo '.kompanion/' >>"$app/.git/info/exclude"
    rev=$(git -C "$app" rev-parse HEAD)
    [ "$3" = none ] || git -C "$app" worktree add -q -b kompanion/two-1 "$copy"
    (cd "$app" && eval "$3")
    said=$(sh "$here/nightly/w2.sh" --judge "$app" "$rev" "$root/$n/out")
    [ "$said" = "$1" ] || {
        echo "FAILED: $2: $said instead of $1"
        cat "$root/$n/out/test.txt"
        exit 1
    }
}
none() { :; }
case_ ok "work that is not saved in Git" 'echo "$good" >"$copy/two.py"'
grep -q '^+    return 2' "$root/1/out/diff.txt" || {
    echo "FAILED: a new file is in the diff"
    exit 1
}
case_ ok "work that is saved in Git" 'echo "$good" >"$copy/two.py"; git -C "$copy" add -A; git -C "$copy" commit -qm two'
case_ ok "work that prints something" 'printf "print(1)\n%s\n" "$good" >"$copy/two.py"'
case_ failed "nothing done" ':'
case_ failed "wrong work" 'echo "two = lambda: 3" >"$copy/two.py"'
case_ failed "a program that ends before the tests" 'echo "import os; os._exit(0)" >"$copy/two.py"'
case_ failed "an unittest of its own" 'echo "print(\"OK\")" >"$copy/unittest.py"'
case_ tests-changed "another test" 'echo "$good" >"$copy/two.py"; echo "import unittest" >"$copy/test_two.py"'
case_ tests-changed "no test, saved in Git" 'echo "$good" >"$copy/two.py"; git -C "$copy" rm -q test_two.py; git -C "$copy" commit -qm two'
case_ no-copy "no copy, not even an empty one" none
case_ no-copy "a copy that is gone" 'rm -rf "$copy"'
case_ several-copies "two copies" 'echo "$good" >"$copy/two.py"; git worktree add -q -b kompanion/b .kompanion/worktrees/b'
case_ original-changed "work in the project's own folder" 'echo "$good" >"$copy/two.py"; echo "$good" >two.py'
case_ original-changed "a commit in the project's own folder" 'echo "$good" >"$copy/two.py"; echo "$good" >two.py; git add -A; git commit -qm two'
echo "the nightly verdict: $n cases ok"
