#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-only
# Runs COMMAND... while holding the heavy-build lock of this user account.
# The lock is an flock target; macOS has no flock command, so Python's fcntl does it.
# Non-blocking: exits 75 (EX_TEMPFAIL) if another build or VM installation holds it.
# A leading -- is dropped. A command that cannot start releases the lock and exits 127
# (not found) or 126 (any other start error).
# When COMMAND is killed, or this script is told to stop, processes that COMMAND started may still
# be running. The lock is then kept (HOLD) for HEAVY_BUILD_HOLD_SECONDS, 600 by default, and a
# message names this process and the way to release the lock at once: check that no cargo,
# xcodebuild or simulator of that build is left, then send this process a plain kill.
# The lock is ~/.local/state/tesatlas/heavy-build unless TESATLAS_HEAVY_BUILD_LOCK names another.
# Usage: scripts/with-heavy-build-lock.sh [--] COMMAND [ARGS...]
set -euo pipefail
[ "${1:-}" != "--" ] || shift
[ $# -ge 1 ] || { echo "usage: $0 [--] COMMAND [ARGS...]" >&2; exit 2; }
# One fixed place, so that every checkout and shell of this account meets the same lock.
LOCK="${TESATLAS_HEAVY_BUILD_LOCK:-${TESLATLAS_HEAVY_BUILD_LOCK:-$HOME/.local/state/tesatlas/heavy-build}}"
case "$LOCK" in /*) ;; *) echo "heavy-build lock path must be absolute" >&2; exit 2 ;; esac
export HEAVY_BUILD_HOLD_SECONDS="${HEAVY_BUILD_HOLD_SECONDS:-600}"
case "$HEAVY_BUILD_HOLD_SECONDS" in *[!0-9]*) echo "HEAVY_BUILD_HOLD_SECONDS must be whole seconds" >&2; exit 2 ;; esac
# Some App scripts still read the earlier name.
export TESATLAS_HEAVY_BUILD_LOCK="$LOCK" TESLATLAS_HEAVY_BUILD_LOCK="$LOCK"
SLOT="${HEAVY_BUILD_SLOT:-all}"
case "$SLOT" in hub|app|all) ;; *) echo "invalid HEAVY_BUILD_SLOT: $SLOT" >&2; exit 2 ;; esac
mkdir -p "$(dirname "$LOCK")"
exec python3 - "$LOCK" "$SLOT" "$@" <<'PY'
import datetime, fcntl, json, os, signal, subprocess, sys, threading, time
lock, slot, cmd = sys.argv[1], sys.argv[2], sys.argv[3:]
fds = []
paths = {}
holder = ''
def acquire(path, mode):
    global holder
    fd = os.open(path, os.O_RDWR | os.O_CREAT, 0o644)
    try:
        fcntl.flock(fd, mode | fcntl.LOCK_NB)
    except BlockingIOError:
        try:
            holder = os.read(fd, 4096).decode('utf-8', 'replace').strip()
        except OSError:
            holder = ''
        os.close(fd)
        return None
    fds.append(fd)
    paths[fd] = path
    return fd

# Shared legacy lock prevents overlap with existing exclusive holders.
legacy = acquire(lock, fcntl.LOCK_EX if slot == 'all' else fcntl.LOCK_SH)
fd = None
if legacy is not None:
    if slot == 'all':
        fd = legacy
        for name in ('hub', 'app'):
            if acquire(lock + '.' + name, fcntl.LOCK_EX) is None:
                fd = None
                break
    else:
        # A slot never borrows another: a busy hub slot makes a Hub build exit 75 (DEC-081),
        # so Hub builds cannot starve App builds.
        fd = acquire(lock + '.' + slot, fcntl.LOCK_EX)
if fd is None:
    records = []
    for path in (lock, lock + '.hub', lock + '.app'):
        try:
            with open(path, 'rb') as handle:
                text = handle.read(4096).decode('utf-8', 'replace').strip()
        except OSError:
            continue
        if text and text not in records:
            records.append(text)
    if holder and holder not in records:
        records.append(holder)
    print("heavy-build lock is held: " + lock + "\n" + "\n".join(records), file=sys.stderr)
    sys.exit(75)
os.environ['TESLATLAS_HEAVY_BUILD_HELD'] = paths[fd]
os.environ['TESATLAS_HEAVY_BUILD_HELD'] = paths[fd]
os.ftruncate(fd, 0)
os.lseek(fd, 0, os.SEEK_SET)
record = {"owner": os.environ.get("USER", "?"), "pid": os.getpid(),
          "started": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
          "command": cmd}
os.write(fd, json.dumps(record).encode())
os.fsync(fd)
owned_signals = {signal.SIGTERM, signal.SIGINT, signal.SIGHUP, signal.SIGALRM}
interrupted = []
forwarded = 0
child = None
containment_failed = False
rc = 0
hold_seconds = int(os.environ['HEAVY_BUILD_HOLD_SECONDS'])

def on_signal(number, frame):
    interrupted.append(number)

def report_failure(stage, error):
    try:
        print('heavy holder ' + stage + ' failure: ' + type(error).__name__,
              file=sys.stderr, flush=True)
    except BaseException:
        pass

def forward_signals():
    global forwarded
    while forwarded < len(interrupted):
        number = interrupted[forwarded]
        forwarded += 1
        if child is not None and child.returncode is None:
            # The registered direct PID cannot be reused before our reap.
            # Signal this child only; never signal the shared holder group.
            try:
                os.kill(child.pid, number)
            except ProcessLookupError:
                pass

def hold_lock():
    # Bounded: an unattended hold must not stop every other build for good.
    deadline = time.monotonic() + hold_seconds
    signals_before = len(interrupted)
    next_message = 0
    while len(interrupted) == signals_before:
        left = deadline - time.monotonic()
        if left <= 0:
            break
        if time.monotonic() >= next_message:
            next_message = time.monotonic() + 60
            try:
                print(f'HOLD: the build was interrupted; pid {os.getpid()} keeps the heavy-build lock '
                      f'for up to {int(left) + 1} s. Check that no process of that build is left, then '
                      f'release the lock at once with: kill {os.getpid()}', file=sys.stderr, flush=True)
            except OSError:
                pass
        time.sleep(min(1, left))

try:
    if threading.active_count() != 1 or signal.getsignal(signal.SIGCHLD) != signal.SIG_DFL:
        raise RuntimeError('single thread and no external child reaper required')
    for number in owned_signals:
        signal.signal(number, on_signal)
    mask = signal.pthread_sigmask(signal.SIG_BLOCK, owned_signals)
    try:
        if interrupted or signal.sigpending() & owned_signals:
            raise InterruptedError('holder interrupted before dispatch')
        def restore_mask():
            signal.pthread_sigmask(signal.SIG_SETMASK, mask - owned_signals)
        try:
            child = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, preexec_fn=restore_mask)
        except OSError as error:
            # No child process exists, so there is nothing to contain: release.
            rc = 127 if isinstance(error, FileNotFoundError) else 126
            print(f"{cmd[0]}: cannot start: {error.strerror or error}", file=sys.stderr, flush=True)
        # Assign the direct Popen child before parent signals are unblocked.
    finally:
        signal.pthread_sigmask(signal.SIG_SETMASK, mask)
    while child is not None and child.returncode is None:
        forward_signals()
        try:
            rc = child.wait(timeout=0.25)
        except subprocess.TimeoutExpired:
            pass
except BaseException as error:
    if child is None:
        # No child exists, so there is nothing to contain: release and exit.
        rc = 127 if isinstance(error, FileNotFoundError) else 126
        report_failure('pre-start', error)
    else:
        containment_failed = True
        report_failure('containment', error)
finally:
    # An exception must not release the flock before the registered child reap.
    while child is not None:
        try:
            forward_signals()
            if child.poll() is not None:
                rc = child.returncode
                if rc < 0:
                    containment_failed = True
                break
        except BaseException as error:
            containment_failed = True
            report_failure('reap', error)
        try:
            time.sleep(5)
        except BaseException:
            containment_failed = True
    # Seal normal release only after direct reap, with no observed/pending
    # interruption. Signals stay blocked during terminal unlock/process exit.
    release_mask = signal.pthread_sigmask(signal.SIG_BLOCK, owned_signals)
    if child is not None and (interrupted or signal.sigpending() & owned_signals or containment_failed):
        signal.pthread_sigmask(signal.SIG_SETMASK, release_mask)
        hold_lock()
        signal.pthread_sigmask(signal.SIG_BLOCK, owned_signals)
        rc = rc or 1
    os.ftruncate(fd, 0)
    for held in reversed(fds):
        fcntl.flock(held, fcntl.LOCK_UN)
        os.close(held)
sys.exit(128 - rc if rc < 0 else rc)
PY
