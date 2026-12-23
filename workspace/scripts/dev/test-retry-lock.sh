#!/bin/bash
# Tests for retry-lock.sh with stand-in commands that fail once and then pass.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
T="$(mktemp -d "${TMPDIR:-/tmp}/test-retry-lock.XXXXXX")"; trap 'rm -rf "$T"' EXIT
fail=0
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: expected $2 got $3"; fail=1; fi; }
export RETRY_LOCK_WAIT=0 RETRY_LOCK_MAX=3
# Attempt 1 prints $2 and exits $1; every later one passes. The attempts are counted in $T/n.
printf '#!/bin/sh\necho x >> "%s/n"\n[ "$(wc -l < "%s/n")" -gt 1 ] && exit 0\nprintf "%%b" "$2"\nexit "$1"\n' "$T" "$T" > "$T/cmd"
chmod +x "$T/cmd"
run() { : > "$T/n"; "$here/retry-lock.sh" "$@" >"$T/out" 2>"$T/err"; }
attempts() { wc -l < "$T/n" | tr -d ' '; }
run "$T/cmd" 75 'lock is held\n'; check "busy lock is retried" 0 $?
check "the reason for the wait is shown" 1 "$(grep -c '| lock is held' "$T/err")"
run "$T/cmd" 1 'build FAIL (75)\n'; check "summary with only busy steps is retried" "0 2" "$? $(attempts)"
run "$T/cmd" 1 'build FAIL (75)\ntests FAIL (1)\n'; check "real failure beside a busy step is returned at once" "1 1" "$? $(attempts)"
check "its output is passed through" 1 "$(grep -c 'tests FAIL (1)' "$T/out")"
run "$T/cmd" 7 'other\n'; check "any other failure is returned at once" "7 1" "$? $(attempts)"
run sh -c 'exit 75'; check "a lock that stays busy ends as 75" 75 $?
exit $fail
