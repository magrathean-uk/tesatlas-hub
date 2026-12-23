## RESULT INV-ha
status: done
summary: Slice is the HA custom component `teslatlas_hub` (candidate 2026.36.2, HA minimum 2026.8.3). It talks only to the Hub HTTP profile; it has no MQTT or TeslaMate code. All Hub routes it calls exist in the Hub router. Two defects: the receipt paths in compatibility/hub.json point at moved files, and the recorded profile hash does not match profile.json.
changes: none in repo; wrote notes only to /Users/owner/dev/source/teslatlas-service/.plan/work/INV-ha/notes.md (Write tool disabled, used heredoc)
verification: clean-development doctor (pass, dot-folder WARN outside slice); git log/ls/find/wc (pass); shasum -a 256 -c SHA256SUMS (pass, 3 files); shasum -a 256 profile.json (computed, mismatches recorded hash); git status --short --ignored and git ls-files (pass); test suite not run (brief forbids)
risks: (1) Receipt paths in compatibility/hub.json are stale, so the compatibility evidence trail is broken. (2) The profile hash mismatch is unexplained and could hide a profile change. (3) Tests not run at this commit, so no pass evidence for 5e39828.
questions_for_g: none
### Findings

**1. exists**
- Component: `custom_components/teslatlas_hub/` (16 .py modules incl. `client.py`, `current_hub_client.py`, `coordinator.py`, `config_flow.py`, `credentials.py`, `sensor.py`, `diagnostics.py`); `manifest.json` (version 2026.36.2, `requirements: []`, `iot_class: local_poll`, config_flow true). Strings and `translations/en.json`.
- Bundled Hub profile: `custom_components/teslatlas_hub/profile/hub-http-v1/1.0.0/` (profile.json, openapi.json, schemas, examples/, sync-regression.json, SHA256SUMS). (notes.md, command 2)
- HACS metadata: `hacs.json` (minimum HA 2026.8.3).
- Tests: `tests/*.py` (15 files incl. test_client, test_config_flow, test_init, test_migration, test_package, test_matrix_live, mac forward tests) and `tests/integration/` (test_current_hub_client.py, test_live_hub.py).
- Tools: `tools/matrix_live.py`, `matrix_contract.py`, `matrix_wire.py`, `matrix-contract.json`, four `ha-*-v1.schema.json`, scripts `mac-hub-forward`, `mac-consumer-forward`, `test-live-hub`.
- Config and build: `pyproject.toml` (python >=3.14.2; dev HA 2026.9.4; floor HA 2026.8.3), `uv.lock`, `compose.yaml` (HA 2026.8.3 image), `compatibility/hub.json`, `.clean-development.json`, `.github/`.
- Docs: `README.md`, `AGENTS.md`, `CLAUDE.md`, `docs/architecture/overview.md`, `docs/guides/docker.md`, `docs/reference/product-versioning.md`, `docs/reference/protocol-readiness.md`, `docs/legal/licensing.md`, `LICENSE`, `NOTICE`.

**2. works**
- HEAD is 5e39828, as the brief states (`git log --oneline -5`).
- Version 2026.36.2 agrees in `manifest.json`, `pyproject.toml`, `compatibility/hub.json`, `docs/reference/product-versioning.md`, `tools/matrix_contract.py:14`, `tests/test_package.py:23` (Grep).
- HA minimum 2026.8.3 agrees in `hacs.json`, `pyproject.toml`, `compose.yaml`, `docs/guides/docker.md:3`, `tests/test_package.py:37`, `tests/test_documentation.py:46` (Grep).
- Profile integrity: `shasum -a 256 -c SHA256SUMS` OK for profile.json, resources.schema.json, sync-regression.json.
- Hub routes called by the client exist in `hub/src/api/server.rs:901-946`: `/.well-known/teslatlas-hub`, `/v1/pairings/{pairing_id}/claim`, `/v1/device/rotate`, `/v1/vehicles`, `/v1/vehicles/{vehicle_id}/current`, `/v1/vehicles/{vehicle_id}/drives`; plus `/healthz` and `/readyz` (`server.rs:901-903`). Client call sites: `current_hub_client.py:332, 370, 447, 471, 500`. Route presence only (Grep); not executed.
- Every component module is imported; `current_hub_client.py` is imported lazily from `client.py:81`. No orphan modules.

**3. broken**
- `compatibility/hub.json` `test_receipt_paths` point at paths that no longer exist (Glob):
  - `hub/docs/development/ha-debian-arm64-container-hub-handoff-2026-09-19-r1.json` is now at `hub/docs/development/archive/2026-09-25-pre-programme/...`.
  - `teslatlas-home-assistant/docs/development/ha-debian-arm64-container-lifecycle-acceptance-2026-09-19-r1.json` is now under `docs/development/archive/`.
- Profile hash mismatch: `compatibility/hub.json` records `b80d940e...d926`; `shasum -a 256 profile.json` gives `5b939b06...9d71`. Cause unknown.
- `tools/matrix-contract.json:288, 295, 302, 309, 316` hold absolute `/Users/owner/dev/source/...` paths. Machine-specific (inferred from names; not tested).

**4. dead candidates**
- `docs/development/archive/` (548K): historical plans, receipts and handoffs; referenced only from other archived files (Grep).
- Superseded-looking handoff pairs: `docs/hub-admission-handoff-2026-09-08.json` and `-2026-10-07.json`; `docs/ha-admission-source-manifest-2026-09-08.json` and `-2026-10-07.json`. `rg 2026-09-08` outside `archive/` finds only `docs/superpowers/plans/2026-09-08-goal-checkpoint.json` and the handoff itself. Which pair is current is inferred (10-07 is newer).
- `docs/superpowers/plans/2026-09-08-goal-checkpoint.json`: unreferenced by active files.
- `.pytest_cache/`, `.ruff_cache/`, `.DS_Store`: on disk, git-ignored, untracked.
- No TODO, FIXME, XXX or HACK markers in component, tests or tools (Grep).

**5. contradictions**
- Brief premise vs code: the brief says the integration talks to Hub API, TeslaMate and MQTT. `rg -i 'mqtt|teslamate'` (excl. uv.lock) hits only `profile/.../field-semantics.json:575` (describes Hub import data, not a runtime dependency) and two archived files. No MQTT or TeslaMate client code exists. `AGENTS.md:13` says the same: Hub HTTP profile only.
- `docs/development/archive/2026-09-08/.../2026-09-08-working-product-plan.md:62` says `hacs.json` declared HA 2026.8.0; current is 2026.8.3. Historical, resolved.
- Archived 2026-08-30 foundation plan records manifest version 0.1.0; current 2026.36.2. Historical.
- `tests/integration/test_current_hub_client.py:169` uses version 2026.26.3 beside 2026.36.2 at line 147. Purpose not checked.

**6. open questions**
- Why the profile hash differs. Settle with `rg -n "sha256" tools/matrix_contract.py` and `rg -n "b80d940e" /Users/owner/dev/source/teslatlas-service`.
- Whether the archived receipts are the intended evidence; if so, update the two `test_receipt_paths` entries. Settle with `git log -p -- compatibility/hub.json`.
- Whether the suite passes at 5e39828: `scripts/dev/run.sh teslatlas-home-assistant uv run --locked pytest`. Not run (needs deps; outside brief).
- Is `test_current_hub_client.py:169` version 2026.26.3 intentional?
- Neighbour (one line): the Hub-side receipt lives in `hub/docs/development/archive/2026-09-25-pre-programme/`; Hub ownership of the profile is outside this slice.
