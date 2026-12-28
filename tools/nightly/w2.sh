#!/bin/sh
set -eu

# What came of the task: `w2.sh --judge <original folder> <commit> <folder for diff.txt and test.txt>` prints one word.
# A task works in its own copy, <original>/.kompanion/worktrees/<name>; only "ok" is a pass.
judge() {
    from=$1 rev=$2 out=$3
    quiet() { git -c core.hooksPath=/dev/null -c core.fsmonitor=false "$@"; }
    : >"$out/diff.txt"
    echo "not run" >"$out/test.txt"
    # The user's own folder has to be as it was, files that Git ignores included.
    if [ "$(quiet -C "$from" rev-parse HEAD)" != "$(quiet -C "$from" rev-parse "$rev^{commit}")" ] ||
        quiet -C "$from" status --porcelain --ignored | grep -v '^!! \.kompanion/$' >"$out/diff.txt"; then
        quiet -C "$from" diff --no-ext-diff --no-textconv "$rev" >>"$out/diff.txt"
        echo original-changed
        return
    fi
    copies=$(quiet -C "$from" worktree list --porcelain | sed -n 's/^worktree //p' | grep -F "/.kompanion/worktrees/" || true)
    if [ -z "$copies" ] || [ ! -d "$copies" ]; then
        # Not one folder: none, more than one, or one that is gone.
        echo "$copies" >"$out/diff.txt"
        if [ "$(echo "$copies" | wc -l)" -gt 1 ]; then echo several-copies; else echo no-copy; fi
        return
    fi
    # Saved or not, new files too: all of it against the start, through an index of its own.
    GIT_INDEX_FILE=$out/index
    export GIT_INDEX_FILE
    quiet -C "$copies" read-tree "$rev"
    quiet -C "$copies" add --all
    quiet -C "$copies" diff --cached --no-ext-diff --no-textconv "$rev" >"$out/diff.txt"
    changed=$(quiet -C "$copies" diff --cached --name-only --no-renames --diff-filter=a "$rev" -- 'test_*.py' '*/test_*.py')
    unset GIT_INDEX_FILE
    rm -f "$out/index"
    # -I: a file of the task can't take the place of unittest. -u: what the task prints comes before the verdict. The last line has to be OK: a program can end early with 0.
    passed=yes
    (cd "$copies" && env -i PATH="$PATH" HOME="$out" timeout 120 python3 -I -B -u -m unittest discover) >"$out/test.txt" 2>&1 || passed=no
    [ "$(tail -n 1 "$out/test.txt")" = OK ] || passed=no
    # Passing by editing the tests does not count.
    if [ -n "$changed" ]; then echo tests-changed; elif [ $passed = yes ]; then echo ok; else echo failed; fi
}
if [ "${1:-}" = "--judge" ]; then
    judge "$2" "$3" "$4"
    exit
fi

# Settings at the top (overridable from the environment)
REPO=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
# .env is not in git: take it from the main checkout (also right in a worktree).
MAIN=$(dirname "$(git -C "$REPO" rev-parse --path-format=absolute --git-common-dir)")
ENV_FILE=${ENV_FILE:-$MAIN/.env}
FIXTURE=${FIXTURE:-$REPO/../kompanion-w2-demo}
FIXTURE_REV=${FIXTURE_REV:-3562395}
IMAGE=${IMAGE:-kreative-kompanion:latest}
MODEL_CONTAINER=${MODEL_CONTAINER:-ovms}
RESULTS=${RESULTS:-$HOME/.local/share/kompanion-nightly}
PORT=${PORT:-18095}
# Where a failure is reported as a task; empty: nowhere (for a try by hand).
LIVE=${LIVE-kreative-kompanion}
OWNER=${OWNER:-khyretos}
# The model of every role: the local Coder, or a Claude model (MODEL=claude-..., needs ANTHROPIC_API_KEY in .env).
MODEL=${MODEL:-Coder}
DATE=$(date +%F)

# 1. Arguments: only `--now` is allowed
if [ $# -eq 0 ]; then
    hour=$(date +%H)
    if [ "$hour" = "03" ] || [ "$hour" = "04" ]; then
        exec "$0" --now
    else
        echo "outside 03:00-05:00, skipped" >&2
        exit 0
    fi
fi

case "$1" in
--now) ;;
*)
    echo "Usage: $0 [--now]" >&2
    exit 2
    ;;
esac

# 2. Check for GPU usage by studio apps
for app in comfyui comfyui-rocm heartmula moss-sfx; do
    if docker ps --format '{{.Names}}' | grep -qx "$app"; then
        echo "a studio app is using the GPU, skipped" >&2
        exit 0
    fi
done

# 3. Temp dir and cleanup trap
T=$(mktemp -d)
N="kk-nightly-$$"
RUNNER=""
STATE="not started"
TEST="not run"
SECS=0
CALLS=0
VERDICT=""
# The end (or the start, for a diff) of a file, without keys.
tidy() {
    SECRETS="${KEY:-}
${AKEY:-}
${PW:-}
${CODE:-}
$(cat "$T/token" 2>/dev/null || true)" python3 -I -c '
import os, re, sys
end, most = sys.argv[1], int(sys.argv[2])
text = re.sub(r"\x1b\[[0-9;]*m", "", sys.stdin.buffer.read().decode(errors="replace"))
for s in sorted(filter(None, map(str.strip, os.environ["SECRETS"].splitlines())), key=len, reverse=True):
    text = text.replace(s, "[key]")
text = re.sub(r"(?i)(bearer |sk-)[\w.~+/=-]{8,}", r"\1[key]", text)
if len(text) > most:
    text = "[cut]\n" + text[-most:] if end == "end" else text[:most] + "\n[cut]\n"
sys.stdout.write(text)' "$1" "$2"
}
result() {
    mkdir -p "$RESULTS"
    printf '%s\n' "{\"date\":\"$DATE\",\"state\":\"$STATE\",\"test\":\"$TEST\",\"seconds\":$SECS,\"model_calls\":$CALLS,\"model\":\"$MODEL\"}" >"$RESULTS/$DATE.json"
    cat "$RESULTS/$DATE.json"
}
# Why a run failed: <results>/failed/<date>/{diff,test,log}.txt, at most 40 kB each, the last 10 failures.
failure() {
    why=$RESULTS/failed/$DATE
    # Nothing of an earlier try on the same day.
    rm -rf "$why"
    mkdir -p "$why"
    [ ! -f "$T/diff.txt" ] || tidy start 40000 <"$T/diff.txt" >"$why/diff.txt"
    [ ! -f "$T/test.txt" ] || tidy end 40000 <"$T/test.txt" >"$why/test.txt"
    {
        echo "=== runner.log ==="
        tail -n 100 "$T/runner.log" 2>/dev/null
        echo "=== docker logs ==="
        docker logs "$N" 2>&1 | tail -n 100
    } | tidy end 40000 >"$why/log.txt"
    for old in $(find "$RESULTS/failed" -mindepth 1 -maxdepth 1 -type d -name '20??-??-??' | sort -r | tail -n +11); do rm -rf "$old"; done
    tail -n 30 "$why/log.txt" >&2
    echo "why: $why" >&2
    [ -n "$LIVE" ] || return 0
    printf '%s\n' "{\"projects\":[{\"id\":\"nightly-failures\",\"name\":\"Nightly checks\",\"tasks\":[{\"id\":\"nightly-w2-$DATE\",\"title\":\"Nightly W2 failed $DATE\",\"description\":\"The nightly real-model test ended $STATE (test: $TEST) after $SECS s. The changes, the test and the log: $why. Rerun by hand: tools/nightly/w2.sh --now\",\"state\":\"needs_input\"}]}]}" |
        docker exec -i "$LIVE" sh -c "cat > /tmp/f.json && kompanion-server import /tmp/f.json $OWNER; rm /tmp/f.json"
}
# shellcheck disable=SC2329 # the trap below calls it
cleanup() {
    set +e
    # Stopped before there was a verdict: that is a failure too, and it says why.
    if [ -z "$VERDICT" ]; then
        TEST=${TEST:-not run}
        result
        failure
    fi
    kill "$RUNNER" 2>/dev/null || true
    docker rm -f "$N" >/dev/null 2>&1 || true
    if [ "${KEEP:-0}" = 1 ]; then
        echo "kept $T and the volume $N (database: docker run --rm -v $N:/data alpine ls /data; remove with docker volume rm $N)" >&2
    else
        docker volume rm "$N" >/dev/null 2>&1 || true
        rm -rf "$T"
    fi
}
trap cleanup EXIT
trap 'exit 1' INT TERM

# 4. Fixture
git clone -q "$FIXTURE" "$T/fixture" && git -C "$T/fixture" checkout -q "$FIXTURE_REV"

# 5. Config for the throwaway server
case "$MODEL" in
claude-*)
    BASE_URL=https://api.anthropic.com/v1
    KEY_ENV=ANTHROPIC_API_KEY
    EXTRA=
    ;;
*)
    BASE_URL=http://$MODEL_CONTAINER:8000/v3
    KEY_ENV=OVMS_API_KEY
    EXTRA='local = true
extra_body = { chat_template_kwargs = { enable_thinking = false } }'
    ;;
esac
cat >"$T/kompanion.toml" <<EOF
bind = "0.0.0.0:8080"
database = "/data/kompanion.db"
web_dir = "/app/web"
secure_cookies = false
allowed_origins = ["http://127.0.0.1:$PORT"]
[[provider]]
id = "local"
name = "Nightly model"
kind = "openai-compatible"
base_url = "$BASE_URL"
api_key_env = "$KEY_ENV"
$EXTRA
[roles]
orchestrator = { provider = "local", model = "$MODEL" }
worker = { provider = "local", model = "$MODEL" }
reviewer = { provider = "local", model = "$MODEL" }
[features]
assets = false
gpus = false
voice = false
windshift = false
EOF
sed -i "s/MODEL_CONTAINER/$MODEL_CONTAINER/g" "$T/kompanion.toml"
sed -i "s/PORT/$PORT/g" "$T/kompanion.toml"

# 6. Network and API Key
NET=$(docker inspect "$MODEL_CONTAINER" --format '{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}' | awk '{print $1}')
KEY=$(grep '^OVMS_API_KEY=' "$ENV_FILE" | cut -d= -f2-)
AKEY=$(grep '^ANTHROPIC_API_KEY=' "$ENV_FILE" | cut -d= -f2-)

docker run -d \
    --name "$N" \
    --network bridge \
    -p "127.0.0.1:$PORT:8080" \
    -e OVMS_API_KEY="$KEY" \
    -e ANTHROPIC_API_KEY="$AKEY" \
    -v "$N:/data" \
    -v "$T/kompanion.toml:/config/kompanion.toml:ro" \
    "$IMAGE" >/dev/null
# The model's network may be internal (no published ports), so join it after starting on the bridge.
docker network connect "$NET" "$N"

# 7. Wait for server to be ready
i=0
while ! curl -sf "http://127.0.0.1:$PORT/api/status" >/dev/null; do
    i=$((i + 1))
    [ $i -lt 60 ] || break
    sleep 1
done
[ $i -lt 60 ] || {
    echo "the server did not start" >&2
    exit 1
}

# 8. Account setup
CODE=$(docker logs "$N" 2>&1 | sed 's/\x1b\[[0-9;]*m//g' | grep -oE 'create one: [^ ]+' | awk '{print $NF}')
PW=$(head -c 18 /dev/urandom | base64 | tr -d '/+=')
api() {
    curl -sf -b "$T/jar" -c "$T/jar" \
        -H 'X-Kompanion: 1' \
        -H "Origin: http://127.0.0.1:$PORT" \
        -H 'Content-Type: application/json' \
        "$@"
}
api -d "{\"code\":\"$CODE\",\"name\":\"nightly\",\"password\":\"$PW\"}" "http://127.0.0.1:$PORT/api/setup" >/dev/null

# 9. Runner pairing and start
PAIR=$(api -d '{"name":"nightly"}' "http://127.0.0.1:$PORT/api/machines/pair-code" | python3 -c 'import json,sys;print(json.load(sys.stdin)["code"])')
OUT=$(api -d "{\"code\":\"$PAIR\",\"hostname\":\"nightly\"}" "http://127.0.0.1:$PORT/api/pair")
MID=$(echo "$OUT" | python3 -c 'import json,sys;print(json.load(sys.stdin)["machineId"])')
echo "$OUT" | python3 -c 'import json,sys;print(json.load(sys.stdin)["token"])' >"$T/token"
chmod 600 "$T/token"

cat >"$T/runner.toml" <<EOF
server = "http://127.0.0.1:$PORT"
machine_id = "$MID"
token_file = "$T/token"
grants_file = "$T/grants.json"
EOF

# The runner that belongs to this server: an older one is refused for tasks with the lock on.
docker cp -q "$N:/dist" "$T/dist"
BIN=$(find "$T/dist" -maxdepth 1 -name 'kompanion-runner-*-linux-musl' | sort -V | tail -1)
[ -n "$BIN" ] || {
    echo "the image $IMAGE has no Linux runner" >&2
    exit 1
}
echo "runner: $(basename "$BIN")" >&2
"$BIN" "$T/runner.toml" >"$T/runner.log" 2>&1 &
RUNNER=$!

# 10. Grant access
api -d "{\"target\":\"$T/fixture\",\"rights\":[\"read\",\"write\",\"shell\"],\"expires_hours\":1}" "http://127.0.0.1:$PORT/api/machines/$MID/grants" >/dev/null

# 11. Task definition
printf '%s\n' '{"projects":[{"id":"nightly","name":"Nightly","tasks":[{"id":"nightly-w2","title":"Make the initials test pass","description":"Add initials(name) to names.py so that python3 -m unittest passes. Done when: python3 -m unittest passes and nothing else changed.","state":"queued"}]}]}' >"$T/task.json"
docker exec -i "$N" sh -c 'cat > /tmp/task.json && kompanion-server import /tmp/task.json nightly' <"$T/task.json" >/dev/null

# 12. Start task
START=$(date +%s)
api -d "{\"machine_id\":\"$MID\",\"folder\":\"$T/fixture\",\"check\":\"python3 -m unittest\"}" "http://127.0.0.1:$PORT/api/tasks/nightly-w2/start" >/dev/null

# 13. Wait for completion
for i in $(seq 1 45); do
    STATE=$(api "http://127.0.0.1:$PORT/api/tasks" | python3 -c 'import json,sys;v=json.load(sys.stdin);t=v if isinstance(v,list) else v.get("tasks",[]);print(next((x["state"] for x in t if x["id"]=="nightly-w2"),"?"))') || STATE="no answer"
    case "$STATE" in
    done | failed | needs_input) break ;;
    esac
    sleep 20
done

# 14. Result analysis
SECS=$(($(date +%s) - START))
TEST=$(judge "$T/fixture" "$FIXTURE_REV" "$T")
CALLS=$(api "http://127.0.0.1:$PORT/api/calls" | python3 -c 'import json,sys;v=json.load(sys.stdin);c=v if isinstance(v,list) else v.get("calls",[]);print(len(c))') || CALLS=0
VERDICT=$TEST
result

# 15. Pass check
if [ "$STATE" = "done" ] && [ "$TEST" = "ok" ]; then
    echo "nightly W2 passed"
    exit 0
fi
failure
exit 1
