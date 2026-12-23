#!/usr/bin/env python3
"""Supervise one command under with-heavy-build-lock.sh; retain the lock on HOLD.

Usage: supervise-command.py SECONDS EXTERNAL_RECEIPT -- COMMAND [ARGS...]
Process settlement is not test, simulator-cleanup, or product acceptance.
"""
import fcntl
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import threading
import time

OWNED_SIGNALS = {signal.SIGTERM, signal.SIGINT, signal.SIGHUP, signal.SIGALRM}


def verify_holder():
    path = Path(os.environ.get('TESLATLAS_HEAVY_BUILD_HELD') or os.environ['TESLATLAS_HEAVY_BUILD_LOCK'])
    if path.is_symlink() or path.resolve(strict=True) != path:
        raise RuntimeError('canonical existing heavy lock required')
    value = json.loads(path.read_bytes())
    if (value.get('pid') != os.getppid()
            or os.getpgid(os.getppid()) != os.getpgrp()
            or value.get('command', [])[1:] != sys.argv):
        raise RuntimeError('exact current wrapper parent/invocation required')
    fd = os.open(path, os.O_RDWR | os.O_NOFOLLOW)
    try:
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return
        fcntl.flock(fd, fcntl.LOCK_UN)
        raise RuntimeError('parent heavy lock not actually held')
    finally:
        os.close(fd)


def main():
    if len(sys.argv) < 5 or sys.argv[3] != '--':
        raise RuntimeError('usage: SECONDS EXTERNAL_RECEIPT -- COMMAND [ARGS...]')
    seconds = int(sys.argv[1])
    if not 0 < seconds <= 3600:
        raise RuntimeError('work deadline must be 1..3600 seconds')
    if threading.active_count() != 1 or signal.getsignal(signal.SIGCHLD) != signal.SIG_DFL:
        raise RuntimeError('single thread and no external child reaper required')
    verify_holder()
    lab = Path(os.environ['TESLATLAS_LAB'])
    receipt = Path(sys.argv[2])
    if not lab.is_absolute() or lab.resolve(strict=True) != lab or not lab.is_dir():
        raise RuntimeError('existing canonical external lab required')
    if (not receipt.is_absolute() or lab not in receipt.parents
            or receipt.parent.resolve(strict=False) != receipt.parent):
        raise RuntimeError('receipt must be below existing lab')
    receipt.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    if receipt.parent.resolve(strict=True) != receipt.parent:
        raise RuntimeError('physical receipt parent required')
    fd = os.open(receipt, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    record = dict(supervisor_pid=os.getpid(), holder_pid=os.getppid(),
                  work_seconds=seconds, term_seconds=5, kill_seconds=5,
                  executable=Path(sys.argv[4]).name, signals=[], errors=[],
                  actor_pid=None, actor_session=None, actor_group=None,
                  leader_reaped=False, group_absent=False, failed=False,
                  hold=False, terminal=False, acceptance=False,
                  automatic_release_after_escalation=False)
    interrupted = []
    child = None

    def flush():
        payload = (json.dumps(record, indent=2) + '\n').encode()
        os.lseek(fd, 0, os.SEEK_SET)
        os.ftruncate(fd, 0)
        remaining = memoryview(payload)
        while remaining:
            written = os.write(fd, remaining)
            if written <= 0:
                raise OSError('receipt write made no progress')
            remaining = remaining[written:]
        os.fsync(fd)

    def safe_flush():
        try:
            flush()
        except BaseException as error:
            record['failed'] = True
            try:
                print('supervision receipt failure: ' + type(error).__name__, file=sys.stderr, flush=True)
            except BaseException:
                pass

    def on_signal(number, frame):
        interrupted.append(number)
        record['failed'] = True

    def settled():
        child.poll()  # Only our direct Popen child; reaping ends signal authority.
        if child.returncode is None:
            return False
        record.update(leader_reaped=True, exit_code=child.returncode)
        try:
            os.killpg(child.pid, 0)  # Observation only, including after leader reap.
        except ProcessLookupError:
            record['group_absent'] = True
            return True
        return False

    def stop():
        for number in (signal.SIGTERM, signal.SIGKILL):
            if child.returncode is None:
                try:
                    # Unreaped direct PID prevents reuse; authenticate the current
                    # session/group before each signal. Never signal after reap.
                    if os.getsid(child.pid) != child.pid or os.getpgid(child.pid) != child.pid:
                        raise RuntimeError('owned actor session identity changed')
                    os.killpg(child.pid, number)
                    record['signals'].append(dict(signal=int(number), leader_unreaped=True,
                                                  current_session_group_verified=True))
                except ProcessLookupError:
                    pass
                except BaseException as error:
                    record['failed'] = True
                    record['errors'].append(dict(stage='signal', kind=type(error).__name__))
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    pass
            if settled():
                return

    try:
        flush()  # Refuse dispatch if initial receipt cannot be retained.
        for number in OWNED_SIGNALS:
            signal.signal(number, on_signal)
        signal.pthread_sigmask(signal.SIG_UNBLOCK, OWNED_SIGNALS)
        deadline = time.monotonic() + seconds
        signal.setitimer(signal.ITIMER_REAL, seconds)
        mask = signal.pthread_sigmask(signal.SIG_BLOCK, OWNED_SIGNALS)
        try:
            def restore_mask():
                signal.pthread_sigmask(signal.SIG_SETMASK, mask - OWNED_SIGNALS)
            child = subprocess.Popen(sys.argv[4:], stdin=subprocess.DEVNULL,
                                     start_new_session=True, preexec_fn=restore_mask)
            record.update(actor_pid=child.pid, actor_session=child.pid, actor_group=child.pid,
                          registered_before_signal_unmask=True)
        finally:
            signal.pthread_sigmask(signal.SIG_SETMASK, mask)
        flush()
        while not interrupted and time.monotonic() < deadline:
            try:
                child.wait(timeout=min(0.25, max(0, deadline - time.monotonic())))
                break
            except subprocess.TimeoutExpired:
                pass
        if interrupted or child.returncode is None:
            record['failed'] = True
            record['deadline_or_interruption'] = True
    except BaseException as error:
        record['failed'] = True
        record['errors'].append(dict(stage='work', kind=type(error).__name__))
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        if child is not None:
            try:
                if not settled():
                    record['failed'] = True
                    record['hold'] = True
                    stop()
            except BaseException as error:
                record['failed'] = True
                record['errors'].append(dict(stage='settlement', kind=type(error).__name__))
            # No universal finite POSIX reap claim. Hold this same parent lock
            # on unresolved actors; no guessed/reused PGID signals or dispatch.
            while True:
                try:
                    if settled():
                        break
                except BaseException as error:
                    record['failed'] = True
                    record['errors'].append(dict(stage='hold', kind=type(error).__name__))
                record['hold'] = record['failed'] = True
                safe_flush()
                try:
                    print('HOLD: owned actor reap/group absence unresolved; heavy lock retained',
                          file=sys.stderr, flush=True)
                    time.sleep(5)
                except BaseException:
                    record['failed'] = True
            if child.returncode != 0:
                record['failed'] = True
            # Hosted App/device actors can escape this process session. Generic
            # group absence cannot certify their cleanup after a killed runner.
            # Retain the same holder for explicit operator recovery after exact
            # owned resource settlement; do not invent a generic approval token.
            if record['signals'] or record.get('deadline_or_interruption') or interrupted or record['hold']:
                record['hold'] = record['failed'] = True
                record['recovery'] = 'operator verifies exact owned resources before holder recovery'
                while True:
                    try:
                        record['received_signals'] = list(interrupted)
                        safe_flush()
                        print('HOLD: escalation/interruption requires exact owned resource settlement; lock retained',
                              file=sys.stderr, flush=True)
                        time.sleep(5)
                    except BaseException:
                        record['failed'] = True
        record.update(terminal=True, received_signals=interrupted)
        safe_flush()
        os.close(fd)
    return 1 if record['failed'] else 0


if __name__ == '__main__':
    sys.exit(main())
