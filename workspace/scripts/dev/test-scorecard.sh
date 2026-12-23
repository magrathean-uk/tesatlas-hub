#!/bin/bash
set -euo pipefail
here="$(cd -- "$(dirname -- "$0")" && pwd)"
PYTHONDONTWRITEBYTECODE=1 python3 - "$here/scorecard" <<'PY'
import csv
from datetime import datetime, timedelta, timezone
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, sys.argv[1])
from tsv import HEADER, METRICS, append

stamp = datetime(2026, 12, 11, 1, tzinfo=timezone.utc)
names = list(METRICS)


def observation(default, changes=None):
    return dict.fromkeys(names, default) | (changes or {})


with tempfile.TemporaryDirectory() as directory:
    scorecard = Path(directory) / "scorecard.tsv"
    baseline = observation((100, 100), {names[-1]: (0, 0)})
    assert all(flags == ("baseline", "baseline") for flags in append(scorecard, stamp, baseline).values())
    first = scorecard.read_text()
    clean = observation((120, 70), {names[-1]: (0, 0)})
    assert all(flags == ("ok", "ok") for flags in append(scorecard, stamp + timedelta(minutes=1), clean).values())
    second = scorecard.read_text()
    assert second.startswith(first)
    change = observation((144, 84), {
        names[0]: (145, 84), names[1]: (144, 85), names[-1]: (1, 0),
    })
    flags = append(scorecard, stamp + timedelta(minutes=2), change)
    assert flags[names[0]] == ("regression", "ok")
    assert flags[names[1]] == ("ok", "regression")
    assert flags[names[2]] == ("ok", "ok")
    assert flags[names[-1]] == ("regression", "ok")
    third = scorecard.read_text()
    assert third.startswith(second)
    with scorecard.open(newline="") as stream:
        rows = list(csv.reader(stream, delimiter="\t"))
    assert tuple(rows[0]) == HEADER
    assert len(rows) == 1 + 3 * len(METRICS)
    assert all([r[1] for r in rows[i:i + len(METRICS)]] == names
               for i in range(1, len(rows), len(METRICS)))
    assert {r[0] for r in rows[-len(METRICS):]} == {"2026-12-11T01:02:00.000Z"}
    for invalid in ({names[0]: (0, 0)}, observation((-1, 0)), observation((False, 0))):
        try:
            append(scorecard, stamp, invalid)
        except ValueError:
            pass
        else:
            raise AssertionError("invalid observation accepted")
        assert scorecard.read_text() == third
    scorecard.write_text(third + "partial")
    try:
        append(scorecard, stamp, clean)
    except ValueError:
        pass
    else:
        raise AssertionError("damaged TSV accepted")
    assert scorecard.read_text() == third + "partial"

print("scorecard TSV fixtures passed")
PY
