#!/bin/sh
# run.sh <test program> <name> <number of tests>: runs the shield's real tests in a container of their own (README.md).
# Fails when a test fails, and when fewer or more tests ran than there are.
set -eu
here=$(dirname "$0")
trap 'docker rm -f "$2" >/dev/null 2>&1 || true; docker rmi "$2" >/dev/null 2>&1 || true' EXIT
docker build -q -t "$2" - <<'IMAGE'
FROM alpine:3
RUN apk add --no-cache -q bubblewrap git
IMAGE
docker create --name "$2" -e HOME=/tmp \
  --user 1000:1000 --cap-drop ALL --security-opt no-new-privileges --network none \
  --security-opt "seccomp=$here/seccomp.json" --security-opt systempaths=unconfined \
  "$2" /tests shield::tests::real:: >/dev/null
docker cp -q "$1" "$2:/tests"
failed=0
docker start -a "$2" > said.txt 2>&1 || failed=1
cat said.txt
[ "$failed" = 0 ] || exit 1
grep -q "^test result: ok\. $3 passed; 0 failed; 0 ignored;" said.txt || { echo "Expected $3 tests to run and pass."; exit 1; }
