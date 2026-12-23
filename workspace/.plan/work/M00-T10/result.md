## RESULT M00-T10
status: partial
summary: tools/gate.sh is committed (5c89581). It runs the pytest, floor pytest and ruff checks, then a compatibility check that compares the `compatibility/hub.json` profile sha256 with the SHA256SUMS hash and requires every receipt path to exist. `--dry-run` prints the checks. The verify command passes. A full gate run would currently fail the receipt check, because the receipts have moved.
changes: tools/gate.sh
verification: `sh -n tools/gate.sh && tools/gate.sh --dry-run` pass. Compat check alone (pytest and ruff steps stripped): profile hash matches, receipts missing, exit 1 (correct behaviour). Full pytest and ruff not run (the dry-run verify does not need them). `git status --porcelain` empty.
risks: 1) `hub.json` `test_receipt_paths` are stale: both receipts now live under `archive/` (hub: `hub/docs/development/archive/2026-09-25-pre-programme/`, HA: `teslatlas-home-assistant/docs/development/archive/`). Until an owner of that file updates the paths, the full gate fails. 2) Receipt paths resolve against the workspace root, taken as the parent of the main checkout's git common dir. `TESLATLAS_WORKSPACE` overrides it. 3) The script needs `python3` for the JSON and hash check.
questions_for_g: Should a later task update `compatibility/hub.json` receipt paths to the archive locations? I recommend yes. The file is outside my ownership.
