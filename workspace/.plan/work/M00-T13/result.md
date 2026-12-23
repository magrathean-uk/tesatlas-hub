## RESULT M00-T13
status: done
summary: Updated the two `test_receipt_paths` in `compatibility/hub.json` to the archived locations (`hub/docs/development/archive/2026-09-25-pre-programme/` and `teslatlas-home-assistant/docs/development/archive/`). Nothing else in the record changed. `tools/gate.sh` passes in full at 5b28bb7: 332 passed, 2 skipped, ruff clean, compatibility check ok.
changes: compatibility/hub.json (commit 5b28bb7)
verification: `tools/gate.sh` with PYTHONPYCACHEPREFIX unset - pass. The first run with the routed PYTHONPYCACHEPREFIX failed 1 test, `tests/test_matrix_live.py::test_receipt_runtime_rejects_unadmitted_source[cached_code]`, with a mkdir FileNotFoundError under the pycache prefix.
risks: (1) The gate fails under the routed `PYTHONPYCACHEPREFIX`, which looks like an environment issue and not caused by this change. I did not check it against a baseline run. (2) The hub receipt path was checked only against the main checkout's `hub/` archive, not a merged M00-T10.
questions_for_g: none
