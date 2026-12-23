## RESULT REPO-03
status: done
summary: Matrix contract re-bound to package-relative paths with hashes of this tree's files. The test now enforces relative, non-escaping paths. gate.sh header no longer assumes a standalone repository root. All brief gates pass on bfb1210 and git status is clean.
changes: home-assistant/tools/matrix-contract.json, home-assistant/tests/test_matrix_live.py, home-assistant/tools/gate.sh (commit bfb1210). pins.json, allow.json and provenance-manifest.json needed no change.
verification: home-assistant: `uv run --locked pytest` pass (368 passed, 2 skipped, 0 failed), `uv run --locked ruff check` pass, `tools/gate.sh` pass. Hub root: verify-repository-layout.py pass, verify-provenance.py pass, verify-name-policy.py --strict pass, verify-own-code.py pass. Mutation check (appended whitespace to ha-flow-v1.schema.json) made the binding test fail, and the file was restored. Logs: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-03/logs/ (pytest.log, ruff.log, gate.log).
risks: No generator exists, so future edits to the bound files need their hashes in matrix-contract.json updated by hand; the test catches any miss. The `docs/` admission JSON files still name the old checkout and are left unedited (see below).
questions_for_g: none
### Findings
No other code or test depended on the old layout. Documentation-only references left unedited:
- `home-assistant/custom_components/teslatlas_hub/manifest.json` lines 6 and 9: old GitHub URLs `magrathean-uk/teslatlas-home-assistant` (shipped metadata; belongs to the pending URL migration in NEXT-RELEASE-URLS.md).
- `home-assistant/AGENTS.md` line 34: the `../scripts/dev/run.sh teslatlas-home-assistant ...` runner name.
- `home-assistant/pyproject.toml` and `uv.lock`: package name `teslatlas-home-assistant` (a package name, not a path).
- `home-assistant/docs/hub-admission-handoff-2026-09-08.json`, `hub-admission-handoff-2026-10-07.json`, `ha-admission-source-manifest-2026-09-08.json`, `ha-admission-source-manifest-2026-10-07.json` and `docs/development/archive/**`: absolute `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant/...` paths and `teslatlas-home-assistant/...` prefixes. These are historical receipts.
- `home-assistant/.github/{SUPPORT,SECURITY,CONTRIBUTING}.md`: legal and owner-controlled, so not edited.
