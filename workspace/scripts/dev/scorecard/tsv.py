"""Store a complete observation and compare each path to its previous value."""
import csv
import fcntl
import io
import os
import stat
import tempfile
from datetime import datetime, timezone

METRICS = {
    "connect_to_first_data_ms": "ms",
    "full_history_ms": "ms",
    "full_history_download_bytes": "bytes",
    "noop_return_ms": "ms",
    "noop_return_download_bytes": "bytes",
    "latest_drive_lag_ms": "ms",
}
HEADER = (
    "observed_at_utc", "metric", "unit", "hub", "teslamate_direct", "hub_regression",
    "teslamate_direct_regression",
)


def regression(value, previous):
    if previous is None:
        return "baseline"
    # Cross-multiply so exactly 20% never trips on binary floating-point rounding.
    return "regression" if 5 * value > 6 * previous else "ok"


def append(path, observed_at, values):
    if values.keys() != METRICS.keys() or any(
        len(pair) != 2 or any(type(value) is not int or value < 0 for value in pair)
        for pair in values.values()
    ):
        raise ValueError("scorecard needs both non-negative values for all metrics")
    if observed_at.utcoffset() != timezone.utc.utcoffset(None):
        raise ValueError("scorecard observation must use UTC")

    # Lock the directory so all writers keep the same lock across a TSV replacement.
    directory = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
    try:
        fcntl.flock(directory, fcntl.LOCK_EX)
        return _append_locked(path, observed_at, values)
    finally:
        os.close(directory)


def _append_locked(path, observed_at, values):
    previous = {}
    old = ""
    mode = 0o600
    if path.exists() or path.is_symlink():
        old_stat = path.lstat()
        if not stat.S_ISREG(old_stat.st_mode):
            raise ValueError("scorecard path must be a regular file")
        mode = stat.S_IMODE(old_stat.st_mode)
        old = path.read_text(encoding="utf-8")
    if old:
        rows = csv.reader(io.StringIO(old), delimiter="\t", strict=True)
        if tuple(next(rows)) != HEADER or not old.endswith("\n"):
            raise ValueError("scorecard header or final newline is invalid")
        for date, metric, unit, hub, direct, hub_flag, direct_flag in rows:
            if (
                METRICS.get(metric) != unit
                or not hub.isascii() or not hub.isdecimal()
                or not direct.isascii() or not direct.isdecimal()
                or hub_flag not in {"baseline", "regression", "ok"}
                or direct_flag not in {"baseline", "regression", "ok"}
                or datetime.fromisoformat(date).utcoffset() != timezone.utc.utcoffset(None)
            ):
                raise ValueError("scorecard contains an invalid row")
            previous[metric] = (int(hub), int(direct))

    flags = {}
    stamp = observed_at.isoformat(timespec="milliseconds").replace("+00:00", "Z")
    fd, temporary = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="") as stream:
            os.fchmod(stream.fileno(), mode)
            stream.write(old)
            writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
            if not old:
                writer.writerow(HEADER)
            for metric, unit in METRICS.items():
                hub, direct = values[metric]
                old_hub, old_direct = previous.get(metric, (None, None))
                flags[metric] = (regression(hub, old_hub), regression(direct, old_direct))
                writer.writerow((stamp, metric, unit, hub, direct, *flags[metric]))
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
    return flags
