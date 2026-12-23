#!/bin/bash
# Runs COMMAND... while holding the workspace heavy-build lock.
# The lock is an flock target; this Mac has no flock command, so Python's fcntl does it.
# Non-blocking: exits 75 (EX_TEMPFAIL) if another build or VM installation holds it.
# A leading -- is dropped. A command that cannot start releases the lock and exits 127
# (not found) or 126 (any other start error).
# Usage: scripts/dev/with-heavy-build-lock.sh [--] COMMAND [ARGS...]
set -euo pipefail
[ "${1:-}" != "--" ] || shift
[ $# -ge 1 ] || { echo "usage: $0 [--] COMMAND [ARGS...]" >&2; exit 2; }
requested_lab="${TESLATLAS_LAB:-}"
requested_lock="${TESLATLAS_HEAVY_BUILD_LOCK:-}"
if [[ -z "${DEV_ENV_LOADED:-}" && -r "$HOME/dev/machine/env.zsh" ]]; then
    . "$HOME/dev/machine/env.zsh"
fi
[[ -z "$requested_lab" ]] || export TESLATLAS_LAB="$requested_lab"
[[ -z "$requested_lock" ]] || export TESLATLAS_HEAVY_BUILD_LOCK="$requested_lock"
: "${TESLATLAS_LAB:?Load ~/dev/machine/env.zsh to select the external private lab}"
LOCK="${TESLATLAS_HEAVY_BUILD_LOCK:-$TESLATLAS_LAB/locks/heavy-build}"
# DEC-160: the renamed App scripts read the new names; export both until the workspace rename (M08-T14).
export TESATLAS_LAB="$TESLATLAS_LAB" TESATLAS_HEAVY_BUILD_LOCK="$LOCK"
SLOT="${HEAVY_BUILD_SLOT:-all}"
case "$SLOT" in hub|app|all) ;; *) echo "invalid HEAVY_BUILD_SLOT: $SLOT" >&2; exit 2 ;; esac
# Check physical storage before mkdir: a leftover mount-point directory must
# never turn the persistent lock into an internal fallback.
python3 - "$TESLATLAS_LAB" "$LOCK" "$HOME" <<'PY'
import os, sys
lab, lock, home = sys.argv[1:]
def refuse(message):
    print('Teslatlas heavy storage unavailable: ' + message, file=sys.stderr)
    raise SystemExit(2)
if not os.path.isabs(lab) or not os.path.isdir(lab):
    refuse('mount the existing external private lab before heavy work')
lab = os.path.realpath(lab)
volume = lab
while not os.path.ismount(volume):
    parent = os.path.dirname(volume)
    if parent == volume:
        refuse('private lab has no mounted volume')
    volume = parent
if volume == os.path.sep or os.stat(lab).st_dev == os.stat(home).st_dev:
    refuse('private lab is on internal or unmounted storage')
if not os.path.isabs(lock):
    refuse('lock path must be absolute')
parent = os.path.realpath(os.path.dirname(lock))
while not os.path.exists(parent):
    parent = os.path.dirname(parent)
if not os.path.isdir(parent) or os.stat(parent).st_dev != os.stat(lab).st_dev or not os.access(parent, os.W_OK | os.X_OK):
    refuse('lock parent must be writable on the private lab volume')
PY
unset requested_lab requested_lock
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
        while True:
            try:
                print('HOLD: interrupted or failed heavy holder; exact owned recovery required; lock retained',
                      file=sys.stderr, flush=True)
                time.sleep(5)
            except BaseException:
                containment_failed = True
    os.ftruncate(fd, 0)
    for held in reversed(fds):
        fcntl.flock(held, fcntl.LOCK_UN)
        os.close(held)
sys.exit(rc)
PY
