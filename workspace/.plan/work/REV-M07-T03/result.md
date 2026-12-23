## RESULT REV-M07-T03
status: done
summary: verdict: approve
reviewed: ecd5318
F1, F2, F3, F5 and F6 are fixed in `ecd5318`, and I found no new defects in the changed lines. F4 is fixed in the workspace working tree but not yet committed there. The profile check now accepts any `hub-http-v1@1.y.z` with minor 3 or higher, matching the 1.3.0 discovery schema (same pattern, 64-character limit). The new tests cover profile acceptance and rejection, claim error statuses, canonical keys winning over legacy aliases, and the client, hash and bundle checksum binding.
changes: none
verification: git diff 63c764b..ecd5318 read in full (6 files); discovery.schema.json pattern compared with the client check - pass; workspace git check-ignore shows the `!M07-T03/evidence.md` exception applies - pass; pytest and ruff not run (read-only brief; the writer reports both passing)
risks: F4 only reaches a fresh workspace once the lead commits `.plan/work/.gitignore` (currently modified) and `.plan/work/M07-T03/evidence.md` (currently untracked) in teslatlas-service
questions_for_g: none
### Findings
- F1 fixed, custom_components/teslatlas_hub/current_hub_client.py:340-348: uses an ASCII `[0-9]+` fullmatch, a 64-character limit and minor >= 3. Non-string values, other majors, other profile names, trailing newlines, non-ASCII digits and suffixes are rejected. This matches discovery.schema.json:82-85 and the additive 1.x policy.
- F2 fixed, tests/integration/test_current_hub_client.py:179-328: covers 4 accepted and 13 rejected profiles. Each rejection is checked to send nothing beyond discovery, so no bearer token is used. Also covers claim statuses 400/401/404/413/415/422 and all four canonical-or-alias pairs in legacy-only, canonical (including zero odometer) and canonical-null modes. The `_current` fixture (:154-172) has no canonical keys, so the legacy-only case really tests the fallback.
- F3 fixed, tests/test_package.py:70-93: hub.json id and revision match PROFILE_ID, and sha256(SHA256SUMS) equals PROFILE_SHA256 and the hash in hub.json. Every per-file sum is checked, and the bundle has no file missing from SHA256SUMS or extra to it. The 1.0.0 test is renamed to the retired bundle and otherwise unchanged (:58-67).
- F4 fixed in the working tree: teslatlas-service `.plan/work/.gitignore:36` adds `!M07-T03/evidence.md`. Both that file and the receipt still need the lead's commit (see risks).
- F5 fixed: docs/architecture/overview.md:5 now names 1.3.0. tests/test_documentation.py:23-29 requires 1.3.0 in each of the four docs and allows 1.0.0 only on lines that say "retired" (only protocol-readiness.md:9).
- F6 fixed, current_hub_client.py:290: 413 is now in the pairing-error set and has a test.
- docs/reference/protocol-readiness.md:13 describes the new acceptance rule accurately. Nothing else changed in the inventory or in either bundle.
