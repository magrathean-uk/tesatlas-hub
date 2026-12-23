#!/bin/bash
# retry-lock.sh CMD...: run CMD; while it fails only because the shared heavy-build lock was busy
# (exit 75, or a plan-gate summary whose every FAIL line is "FAIL (75)"), wait RETRY_LOCK_WAIT seconds
# (default 60) and retry, up to RETRY_LOCK_MAX (default 30) times.
# Any other outcome is returned as is, also a real failure beside a busy step. The output of the last attempt is
# passed through; of each earlier one the last lines go to standard error.
set -u
max=${RETRY_LOCK_MAX:-30}
wait=${RETRY_LOCK_WAIT:-60}
busy() { [ "$rc" -eq 75 ] || { grep -q "FAIL (75)" "$log" && ! grep "FAIL" "$log" | grep -qv "FAIL (75)"; }; }
log=$(mktemp "${TMPDIR:-/tmp}/retry-lock.XXXXXX")
for ((i = 1; i <= max; i++)); do
  "$@" >"$log" 2>&1; rc=$?
  if [ "$rc" -ne 0 ] && busy; then
    [ "$i" -lt "$max" ] || break
    echo "retry-lock: attempt $i busy (lock), waiting $wait s; its last lines:" >&2
    tail -n 5 "$log" | sed 's/^/    | /' >&2
    sleep "$wait"; continue
  fi
  cat "$log"; rm -f "$log"; exit "$rc"
done
cat "$log"; rm -f "$log"; echo "retry-lock: lock still busy after $max attempts" >&2; exit 75
