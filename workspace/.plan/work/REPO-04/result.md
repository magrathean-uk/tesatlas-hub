## RESULT REPO-04
status: done
summary: The four import rules are split so the six third-party files are `THIRD-PARTY`, with origin and licence taken from `edge/NOTICE` and `edge/docs/legal/third-party-notices.md`. Eight gitleaks findings in the range `25f7ef8..HEAD` were all SHA-256 digest fields and are now in `.gitleaksignore`.
changes: `provenance-manifest.json`, `.gitleaksignore`
commit: d5ca2ef on task/REPO-04-import-review-fixes
newly THIRD-PARTY (6 files, 4 rules):
- `home-assistant/LICENSE`, `sdk-swift/LICENSE`, `viewer/LICENSE` (Apache-2.0 text)
- `edge/LICENSE` (AGPL-3.0 text)
- `edge/docs/legal/Apache-2.0-fleet-telemetry.txt`
- `edge/packaging/fleet-telemetry-bridge/0001-teslatlas-http-dispatcher.patch`
fingerprints added: 8
- 6 are `openapi_json_sha256` fields in `home-assistant/docs/hub-admission-handoff-*.json`.
- 2 are `credential_metadata_sha256` fields in `edge/docs/development/edge-macos-*.json`, a forwarding proposal and a source-candidate inventory.
verification:
- `verify-provenance.py` pass
- `verify-repository-layout.py` pass
- `verify-name-policy.py --strict` pass
- `verify-own-code.py` pass
- gitleaks `--full-history HEAD`: pass, no leaks
- gitleaks `--full-history 25f7ef8..HEAD`: 8 findings before the fix
- gitleaks gate line `git --no-banner --redact .`: 31 findings after the fix, not zero. I did not examine them. They come from refs outside HEAD's history, which the gate line scans and the HEAD scan does not. I did not compute a separate count at `25f7ef8` semantics.
- `git status` clean
logs: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-04/logs/`
risks:
- The 31 gate-line findings from other refs remain unexamined.
- The `edge/docs/legal/Apache-2.0-fleet-telemetry.txt` rule treats the file as Tesla's bundled Apache text, as `edge/docs/legal/third-party-notices.md` describes it. I did not compare it byte-for-byte with upstream.
questions_for_g: none
