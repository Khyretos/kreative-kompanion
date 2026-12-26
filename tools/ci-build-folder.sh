# shellcheck shell=sh
# Sourced by the build jobs, which share a volume between runs. Sets CARGO_TARGET_DIR to a folder that no other job uses at
# the same time: another one could empty it, or put its own test program in the place of ours. When the first folder is
# busy there is a second one, so a job seldom waits and does not keep a runner from other work.
#
# The lock belongs to this shell: it ends with the job, also after a crash or a cancel.
build_root="${CARGO_TARGET_DIR:?}"
build_folder() {
    for folder in "$build_root" "$build_root/.second"; do
        mkdir -p "$folder"
        exec 9>"$folder/.in-use"
        if flock -n 9; then return 0; fi
    done
    return 1
}
tries=0
until build_folder; do
    tries=$((tries + 1))
    if [ "$tries" -gt "${BUILD_FOLDER_TRIES:-120}" ]; then
        echo "Both build folders are still in use by other jobs after 10 minutes. Run this job again later."
        exit 1
    fi
    [ "$tries" -gt 1 ] || echo "Both build folders are in use, waiting for one."
    sleep 5
done
export CARGO_TARGET_DIR="$folder"
# Start a folder over when it gets too big, so the cache can't fill the disk. `*` leaves the lock and the second folder alone.
most=8000
[ "$folder" = "$build_root" ] || most=4000
size=$(du -sm "$folder"/* 2>/dev/null | awk '{ all += $1 } END { print all + 0 }')
[ "$size" -lt "${BUILD_FOLDER_MOST:-$most}" ] || rm -rf "${folder:?}"/*
