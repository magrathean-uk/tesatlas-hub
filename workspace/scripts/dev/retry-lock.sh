#!/bin/bash
# retry-lock.sh CMD...: run CMD; while it fails only because the shared heavy-build lock was busy
# (exit 75, or a plan-gate summary line "FAIL (75)"), wait 60 s and retry, up to RETRY_LOCK_MAX (default 30) times.
# Any other outcome is returned as is. Output of the last attempt is passed through.
set -u
max=${RETRY_LOCK_MAX:-30}
log=$(mktemp "${TMPDIR:-/tmp}/retry-lock.XXXXXX")
for ((i = 1; i <= max; i++)); do
  "$@" >"$log" 2>&1; rc=$?
  if [ "$rc" -ne 0 ] && { [ "$rc" -eq 75 ] || grep -q "FAIL (75)" "$log"; }; then
    echo "retry-lock: attempt $i busy (lock), waiting" >&2; sleep 60; continue
  fi
  cat "$log"; rm -f "$log"; exit "$rc"
done
cat "$log"; rm -f "$log"; echo "retry-lock: lock still busy after $max attempts" >&2; exit 75
