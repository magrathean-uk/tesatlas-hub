#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-only
# Tests with-heavy-build-lock.sh against a temporary lock under $TMPDIR.
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
W="$here/with-heavy-build-lock.sh"
dir="$(mktemp -d "${TMPDIR:-/tmp}/test-heavy-lock.XXXXXX")" || exit 2
trap 'rm -rf "$dir"' EXIT
unset HEAVY_BUILD_SLOT HEAVY_BUILD_HOLD_SECONDS TESLATLAS_HEAVY_BUILD_HELD
export TESATLAS_HEAVY_BUILD_LOCK="$dir/lock"
fail=0
check() { # name expected actual
    if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: expected $2 got $3"; fail=1; fi
}
run() { perl -e 'alarm shift; exec @ARGV or die' 20 "$W" "$@" >"$dir/out" 2>"$dir/err"; }
run -- true; check "leading -- runs true" 0 $?
run -- /nonexistent/cmd-$$; check "missing command" 127 $?
run true; check "lock free after missing command" 0 $?
: > "$dir/noexec"; run -- "$dir/noexec"; check "not executable" 126 $?
rm -f "$dir/noexec"
run sh -c 'exit 7'; check "exit code passes through" 7 $?
perl -e 'alarm shift; $SIG{CHLD}="IGNORE"; exec @ARGV or die' 20 "$W" true >"$dir/out" 2>"$dir/err"
check "non-OSError before child exits 126" 126 $?
run true; check "lock free after non-OSError failure" 0 $?
python3 - "$dir/lock" "$W" <<'PY'
import fcntl, os, subprocess, sys
fd = os.open(sys.argv[1], os.O_RDWR | os.O_CREAT, 0o644)
fcntl.flock(fd, fcntl.LOCK_EX)
os.write(fd, b'{"owner":"test-holder"}')
r = subprocess.run([sys.argv[2], "--", "true"], capture_output=True, timeout=20)
sys.exit(0 if r.returncode == 75 and b"test-holder" in r.stderr else 1)
PY
check "held lock exits 75 with holder" 0 $?
python3 - "$W" <<'PY'
import os, subprocess, sys
wrapper = sys.argv[1]
def holder(slot):
    env = dict(os.environ, HEAVY_BUILD_SLOT=slot)
    p = subprocess.Popen([wrapper, 'sh', '-c', 'echo ready; sleep 3'],
                         env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    assert p.stdout.readline().strip() == 'ready'
    return p
def attempt(slot):
    r = subprocess.run([wrapper, 'true'], env=dict(os.environ, HEAVY_BUILD_SLOT=slot),
                       capture_output=True, text=True, timeout=10)
    if r.returncode == 75:
        assert '"pid"' in r.stderr and 'sleep 3' in r.stderr, r.stderr
    return r.returncode
procs = []
try:
    procs.append(holder('hub'))
    # A busy hub slot never borrows app (DEC-081): a second Hub build exits 75 and App still runs.
    assert attempt('hub') == 75 and attempt('all') == 75 and attempt('app') == 0
    assert procs.pop().wait(timeout=20) == 0
    procs.append(holder('app'))
    assert attempt('hub') == 0 and attempt('all') == 75 and attempt('app') == 75
    assert procs.pop().wait(timeout=20) == 0
    procs.append(holder('all'))
    assert attempt('hub') == 75 and attempt('app') == 75
    assert procs.pop().wait(timeout=20) == 0
    assert attempt('invalid') == 2
    held = subprocess.run([wrapper, 'sh', '-c', 'echo $TESLATLAS_HEAVY_BUILD_HELD'],
                          env=dict(os.environ, HEAVY_BUILD_SLOT='app'), capture_output=True, text=True)
    assert held.stdout.strip().endswith('lock.app'), held.stdout
finally:
    for p in procs:
        p.wait(timeout=20)
PY
check "slot contention, no hub-to-app borrowing and exclusive mode" 0 $?
HEAVY_BUILD_HOLD_SECONDS=1 run sh -c 'kill -KILL $$'; check "killed command ends as 128 + signal" 137 $?
check "hold names the process to end" 1 "$(grep -cE 'HOLD: .*kill [0-9]+$' "$dir/err")"
run true; check "lock free after the hold" 0 $?
python3 - "$W" <<'PY'
import os, signal, subprocess, sys
wrapper = sys.argv[1]
holder = subprocess.Popen([wrapper, 'sh', '-c', 'echo ready; exec sleep 30'], stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, text=True, env=dict(os.environ, HEAVY_BUILD_HOLD_SECONDS='300'))
try:
    assert holder.stdout.readline().strip() == 'ready'
    holder.send_signal(signal.SIGTERM)
    assert holder.stderr.readline().startswith('HOLD: ')
    assert subprocess.run([wrapper, 'true'], capture_output=True, timeout=10).returncode == 75
    holder.send_signal(signal.SIGTERM)
    assert holder.wait(timeout=10) == 143
    assert subprocess.run([wrapper, 'true'], capture_output=True, timeout=10).returncode == 0
finally:
    if holder.poll() is None:
        holder.kill()
        holder.wait()
PY
check "a stopped build holds the lock until a second signal" 0 $?
exit $fail
