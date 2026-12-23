## RESULT M07-T02
status: partial
summary: DEC-005 applied and signing-key mismatch fixed. Full protocol verification remains blocked by sandbox socket and process-inspection restrictions. Detailed dispositions: /Users/owner/dev/source/teslatlas-service/.plan/work/M07-T02/notes.md
changes:

- docs/development/v7/hub-http-v1-profile.md
- protocol/.gitignore
- protocol/README.md
- protocol/conformance/run
- protocol/docs/reference/current-hub.md
- protocol/docs/reference/hub-sync.md
- protocol/docs/reference/product-versioning.md
- protocol/docs/reference/verification.md
- protocol/docs/reference/versioning.md
- protocol/profiles/hub-sync-v1/1.3.0/SHA256SUMS
- protocol/profiles/hub-sync-v1/1.3.0/profile.json
- protocol/profiles/hub-sync-v1/1.4.0/SHA256SUMS
- protocol/profiles/hub-sync-v1/1.4.0/fixture-signing-keys.json
- protocol/profiles/hub-sync-v1/1.4.0/profile.json
- protocol/profiles/hub-sync-v1/1.4.0/signing-keys.schema.json
- protocol/profiles/hub-sync-v1/1.5.0/SHA256SUMS
- protocol/profiles/hub-sync-v1/1.5.0/profile.json
- protocol/tests/test_hub_http_12_profile.py
- protocol/tests/test_hub_sync_14_profile.py
- protocol/tests/test_hub_sync_15_profile.py
- protocol/tests/test_hub_sync_profile.py
- protocol/tools/build_hub_sync_14_profile.py
- protocol/tools/build_hub_sync_15_profile.py
- protocol/tools/build_hub_sync_profile.py
- protocol/tools/check
- src/api/public_query.rs

verification: tools/check FAIL from sandbox restrictions; all five generator checks PASS; 12 final focused tests PASS; conformance/run PASS 65/65; strict name-policy, layout and provenance verifiers PASS; git diff --check PASS.
risks: Full protocol gate requires execution outside the sandbox. Evidence: /Users/owner/dev/source/teslatlas-service/.plan/work/M07-T02/evidence.md
questions_for_g: none

### Findings

1. Served sync statuses: protocol/profiles/hub-sync-v1/1.3.0/profile.json:78 and protocol/profiles/hub-sync-v1/1.4.0/profile.json:38.
2. Frozen HTTP 1.2 bytes preserved; retirement recorded at protocol/README.md:26.
3. Shared signing-key identity corrected at protocol/profiles/hub-sync-v1/1.4.0/signing-keys.schema.json:21; regression at protocol/tests/test_hub_sync_14_profile.py:101.
4. Current guide and walkthrough updated at protocol/docs/reference/current-hub.md:6.
5. README claims corrected at protocol/README.md:20.
6. Implemented HTTP 1.3 contract documented at docs/development/v7/hub-http-v1-profile.md:1; stale comments corrected at src/api/public_query.rs:29.
7. Served-status wording corrected at protocol/docs/reference/verification.md:20.
8. Candidate wording corrected at protocol/docs/reference/product-versioning.md:19 and protocol/docs/reference/hub-sync.md:198.
9. SDK comments are outside scope; unchanged error and device-name rules verified. Disposition recorded in notes.md.
11. Architecture anchor is outside scope; correct discovery anchor src/api/server.rs:1477 recorded in notes.md.
12. DEC-005 ruling reflected at docs/development/v7/hub-http-v1-profile.md:4.
13. Live-wire document is outside scope; correct predecessor-rule anchor src/api/server/hub_sync_v1.rs:851 recorded in notes.md.
dispatch: committed edfaa05 on task/M07-T02-profile-statuses (26 paths: docs/development/v7/hub-http-v1-profile.md, protocol/.gitignore, protocol/README.md, protocol/conformance/run, protocol/docs/reference/current-hub.md, protocol/docs/reference/hub-sync.md, protocol/docs/reference/product-versioning.md, protocol/docs/reference/verification.md, ...)
