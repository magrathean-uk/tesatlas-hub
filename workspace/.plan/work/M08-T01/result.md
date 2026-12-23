## RESULT M08-T01
status: partial
summary: Finding 1: import is now marked planned in section 4 and the principles, with an import prerequisite banning any import or collection step until the M02 import guards and Mac-app guards are approved. The source-key read and local write is named as forbidden. Finding 2: install now says opening the app does not start the Hub; setup, diagnostics and **Start Hub** do, and beta startup behaviour is planned. Partial because `verify-name-policy.py --strict` fails (see risks).
changes: docs/operations/beta-side-by-side.md (commit 4e23f5a); provenance-manifest.json untouched
verification: `test -s` pass; `verify-provenance.py` pass (1691 files); `verify-name-policy.py --strict` FAIL with "entry count mismatch: cleanroom-protected-owner-file expected 1 actual 0", identical at f08e260 without my edit
risks: the name-policy failure comes from `scripts/name-policy/allow.json:6588`, which is outside this block's files, so the coordinator needs to decide who fixes it. The runbook text is not implicated.
questions_for_g: none
