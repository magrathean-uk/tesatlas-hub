#!/bin/bash
# day-lane.sh: one heavy job of this workspace at a time while the owner works on the Mac.
#
#   scripts/dev/day-lane.sh LABEL -- COMMAND [ARG ...]
#
# Between 07:00 and 23:00 GMT a job first waits for this workspace's day lane (one holder), then
# for a host-wide heavy slot (Plan Creator's hostload.sh, --strict, --wait 14400), and only then
# runs COMMAND. By day the slot is taken only while the 1-minute load average is at most 100 (the
# owner's overload rule). In the night window the lane is not taken, so two jobs may run (the host's
# two slots), and there is no load gate.
# A label that starts with "prio-" goes before the others that wait for the lane.
# The lane is an flock on a file under the lab's locks folder, taken with Python's fcntl (this Mac
# has no flock command); a holder that dies releases it. Nothing here changes priority: run cargo
# through scripts/dev/run-worktree.sh, which applies nice -n 12 and the 3 jobs / 3 test threads.
# Exit code: COMMAND's, or hostload's (75 deferred, 124 timeout), or 2 for a usage error.
set -euo pipefail
if [[ $# -lt 3 || "$2" != "--" ]]; then
  echo "Usage: scripts/dev/day-lane.sh LABEL -- COMMAND [ARG ...]" >&2
  exit 2
fi
label="$1"; shift 2
lab="${TESLATLAS_LAB:-/Volumes/4TB/dev/lab/teslatlas-v7}"
if [[ ! -d "$lab/locks" ]]; then
  echo "day-lane: $lab/locks is missing (is the 4TB attached?)" >&2
  exit 2
fi
# App test runs (xcodebuild test) need the owner at the Mac. A test host that Xcode starts while the
# owner has been away for a while blocks at its first file outside its own bundle and stays blocked
# until he is back; the job then keeps a host slot for hours (DEC-231, DEC-238). So a job that would
# run the app tests is refused at once, with exit code 75 and before it queues, when a hold file
# exists or when the last keyboard or pointer input is older than APP_TESTS_MAX_IDLE seconds
# (default 600). A caller whose command names xcodebuild or the app test scripts but starts no app
# test for this job (a build, a Rust-only proof run by a shared driver) says so with
# DAY_LANE_NO_APP_TESTS=1.
hold="$lab/locks/app-tests-hold"
if [[ "${DAY_LANE_NO_APP_TESTS:-}" != "1" ]]; then
  hit=0
  for arg in "$@"; do
    case "$arg" in *test-macos-appkit*|*xcodebuild*) hit=1 ;; esac
    if [[ $hit -eq 0 && -f "$arg" && -r "$arg" ]] && grep -qE "test-macos-appkit|xcodebuild" "$arg" 2>/dev/null; then
      hit=1
    fi
  done
  if [[ $hit -eq 1 ]]; then
    if [[ -f "$hold" ]]; then
      echo "day-lane: app tests are on hold on this Mac ($label was not queued):" >&2
      cat "$hold" >&2
      exit 75
    fi
    # awk reads ioreg to its end: an early exit would break the pipe, and under pipefail the lane.
    idle="$(ioreg -c IOHIDSystem 2>/dev/null | awk '/HIDIdleTime/ && !seen {printf "%d", $NF/1000000000; seen=1}' || true)"
    max="${APP_TESTS_MAX_IDLE:-600}"
    # DEC-251 (G, 20 Nov 2026): app tests may run while the owner is away; only a locked screen
    # (where the test host blocks on protected files) still refuses them.
    locked="$(ioreg -n Root -d1 -a 2>/dev/null | grep -A1 CGSSessionScreenIsLocked | grep -c '<true/>' || true)"
    if [[ "${locked:-0}" -ge 1 && -n "$idle" && "$idle" -gt "$max" ]]; then
      echo "day-lane: app tests were not queued ($label): the owner has been away from the Mac for ${idle} s." >&2
      echo "A test host started now would block at its first file outside its bundle until he is back." >&2
      echo "Do not retry and never stop a test host that is already running. Finish everything else" >&2
      echo "(cargo checks and tests, the four gates, your notes) and report the app tests as NOT RUN:" >&2
      echo "owner away. The lead runs them when the owner is at the Mac." >&2
      exit 75
    fi
  fi
fi
exec python3 -I -c '
import fcntl, glob, os, subprocess, sys, time

lock, label, cmd = sys.argv[1], sys.argv[2], sys.argv[3:]
queue = lock + ".queue"
os.makedirs(queue, mode=0o700, exist_ok=True)

def wide():
    # Machine load rules (manager, 22 Nov 2026 16:15 GMT): two host slots on the whole Mac, so this workspace takes one lane.
    return False

def night():
    # Night window (G, 22 Nov 2026): 00:00 to 06:00 Mac local time; nothing new at night size after 05:15.
    t = time.localtime()
    return t.tm_hour < 5 or (t.tm_hour == 5 and t.tm_min < 15)

def alive(path):
    try:
        os.kill(int(path.rsplit("-", 1)[1]), 0)
        return True
    except (ProcessLookupError, ValueError):
        return False
    except PermissionError:
        return True

ticket = os.path.join(queue, "%d-%020d-%d" % (0 if label.startswith("prio-") else 1, time.time_ns(), os.getpid()))
with open(ticket, "w") as handle:
    handle.write(label + "\n")
held = None
try:
    while not night():
        # Two lanes (manager ruling 20 Nov 2026, 05:30 GMT): this workspace may hold two heavy jobs at once.
        fd = None
        lanes = (lock, lock + ".2") if wide() else (lock,)
        for path in lanes:
            cand = os.open(path, os.O_CREAT | os.O_RDWR, 0o600)
            try:
                fcntl.flock(cand, fcntl.LOCK_EX | fcntl.LOCK_NB)
                fd = cand
                break
            except BlockingIOError:
                os.close(cand)
        if fd is None:
            time.sleep(3)
            continue
        waiting = []
        for path in sorted(glob.glob(os.path.join(queue, "*"))):
            if alive(path):
                waiting.append(path)
            else:
                try:
                    os.remove(path)
                except FileNotFoundError:
                    pass
        if not waiting or ticket in waiting[:(2 if wide() else 1)]:
            held = fd
            break
        fcntl.flock(fd, fcntl.LOCK_UN)
        os.close(fd)
        time.sleep(3)
finally:
    try:
        os.remove(ticket)
    except FileNotFoundError:
        pass
hold = "/Volumes/4TB/dev/work/jobs/tesatlas/HOLD"
while os.path.exists(hold):
    # Manager hold: no new heavy job until the manager release line removes this file.
    time.sleep(30)
hostload = os.path.expanduser("~/.agents/skills/plan/scripts/hostload.sh")
env = dict(os.environ)
# Slot and load limits come from hostload itself (DEC-050 relay, 29 Nov 2026).
code = subprocess.call([hostload, "run", "--strict", "--wait", "14400", "--label", label, "--"] + cmd, env=env)
if held is not None:
    os.close(held)
sys.exit(code)
' "$lab/locks/day-lane" "$label" "$@"
