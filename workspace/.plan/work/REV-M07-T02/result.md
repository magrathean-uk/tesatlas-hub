## RESULT REV-M07-T02
status: done
summary: verdict: approve
reviewed: edfaa05 (base fdf932b)
DEC-005 statuses are applied, and the signing-keys schema now matches the document the server returns. No `hub-http-v1@1.2.0` byte changed. Every digest that changed is updated wherever it is pinned. The only `public_query.rs` changes are comments and an example path. Details: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M07-T02/notes.md
changes: /Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-M07-T02/notes.md only
verification: shasum -c of SHA256SUMS in sync 1.3.0, 1.4.0 and 1.5.0 pass; git diff --quiet on protocol/profiles/hub-http-v1 passes (unchanged); verify-name-policy --strict pass (0 errors), verify-repository-layout pass, verify-provenance pass; searches for the old digests in the repo and workspace found no remaining pins (one archived plan only); no builds or tests run (read-only)
risks: unlinked tools/check now runs .venv/bin/python instead of uv run, which would break only if UV_PROJECT_ENVIRONMENT were set (it is not); the 1.4.0 key schema const was edited in place rather than in a new revision, which DEC-005 directs; items 11 and 13 still need their owners to apply the recorded anchors
questions_for_g: none
### Findings
1. Statuses, constants and selector: met.
   - Sync 1.3.0 is served at protocol/profiles/hub-sync-v1/1.3.0/profile.json:78 and sync 1.4.0 at 1.4.0/profile.json:38; both were rebuilt by the generators (tools/build_hub_sync_profile.py:1179, tools/build_hub_sync_14_profile.py:243).
   - Sync 1.5.0 stays a candidate (1.5.0/profile.json:263) and HTTP 1.3.0 stays served.
   - HTTP 1.2.0 profile.json:898 still says served, which is correct under the frozen-byte rule. Its retirement is recorded in README.md:26, verification.md:18 and hub-http-v1-profile.md:10.
   - The constants already matched DEC-005 and are unchanged: src/api/server.rs:101, :106 and :1477, and the selector in hub_sync_v1.rs:209-223.
2. Items 1 to 8 and 12 are fixed in the tree. Items 9, 11 and 13 are outside the task's file list; the writer recorded each with the correct anchor in M07-T02/notes.md. Accepted.
3. Signing keys: met.
   - The 1.4.0 schema now differs from the 1.3.0 schema only in $id, and profile_id is still an exact const, so verification is no weaker.
   - The server sends profile_id hub-sync-v1@1.3.0 (src/api/server.rs:2017-2035), so schema and server agree.
   - The fixture uses the same published fixture key as 1.3.0, with only vehicle_id different. No real key was added.
   - A regression test was added at protocol/tests/test_hub_sync_14_profile.py:101-113.
4. Frozen bytes: met. hub-http-v1/** is unchanged. Changed files under protocol/profiles/ fall into four kinds:
   - Status metadata DEC-005 requires: 1.3.0/profile.json and the status line in 1.4.0/profile.json.
   - Contract fix under DEC-005 item 3: 1.4.0/signing-keys.schema.json, 1.4.0/fixture-signing-keys.json, and the new signing_keys rule block in 1.4.0/profile.json.
   - Wording only: the key rule text in 1.5.0/profile.json.
   - Digests that follow the changes above: the three SHA256SUMS files, previous_profile_sha256 in 1.4.0 and 1.5.0 (each equals the predecessor's SHA256SUMS hash) and the inherited digests in 1.5.0.
   - src/sync/hub_pack.rs pins none of these files. Rust tests read only the unchanged sync 1.3.0 examples.
5. src/api/public_query.rs: met.
   - Comments at :29, :194, :204, :295 and :371 now say 1.3.0, and the test at :739 now reads the 1.3.0 examples.
   - Those examples carry next_cursor values identical to 1.2.0, and cursor.schema.json is identical apart from $id.
   - The comments that describe the 1.2.0 aliases correctly keep 1.2.0.
6. Names and secrets: met. No source-project name or secret-like string was added, and the name-policy check passes in strict mode.
7. Non-blocking:
   - protocol/tools/check and conformance/run gained support for a linked .venv. This is an environment workaround, within the task's files but beyond DEC-005.
   - The commit subject is cut off ("... Full").
