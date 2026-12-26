#!/bin/sh
# Tests tools/ci-build-folder.sh: every job gets a folder of its own, and a job that ends in any way gives it back.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
fail() {
    echo "FAILED: $1"
    exit 1
}
# A job: takes a folder, says which one, and does $1.
job() {
    CARGO_TARGET_DIR="$root/target" sh -euc '. "$1/ci-build-folder.sh"; echo "$CARGO_TARGET_DIR" > "$2"; eval "$3"' job "$here" "$2" "$1"
}
said() {
    for _ in $(seq 50); do
        [ -s "$1" ] && break
        sleep 0.1
    done
    cat "$1"
}

job 'exec sleep 60' "$root/a" &
a=$!
[ "$(said "$root/a")" = "$root/target" ] || fail "the first job gets the first folder"
job 'exec sleep 60' "$root/b" &
b=$!
[ "$(said "$root/b")" = "$root/target/.second" ] || fail "the second job gets the other folder, without waiting"

out=$(BUILD_FOLDER_TRIES=0 job true "$root/c") && fail "a third job may not go on"
echo "$out" | grep -q "still in use" || fail "it says why: $out"

touch "$root/target/theirs" "$root/target/.second/theirs"
pkill -9 -P "$a" 2>/dev/null || true
kill -9 "$a" 2>/dev/null || true
wait "$a" 2>/dev/null || true
BUILD_FOLDER_MOST=0 job true "$root/d" || fail "a job that was killed gives its folder back"
[ "$(cat "$root/d")" = "$root/target" ] || fail "the free folder is the first one"
[ ! -e "$root/target/theirs" ] || fail "a folder that is too big starts over"
[ -e "$root/target/.second/theirs" ] || fail "the folder of the other job stays as it is"

pkill -9 -P "$b" 2>/dev/null || true
kill -9 "$b" 2>/dev/null || true
wait "$b" 2>/dev/null || true
echo "Build folders: all good."
