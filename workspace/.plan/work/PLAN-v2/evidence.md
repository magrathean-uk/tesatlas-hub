# PLAN-v2 evidence (Hub plan v2, mode reset)

Commands run by the PLAN-v2 worker, read-only, in `/Users/owner/dev/source/teslatlas-service/hub` at hub@734fc0a (tree clean), `PYTHONDONTWRITEBYTECODE=1`.

1. `python3 scripts/verify-repository-layout.py` exit 0
2. `python3 scripts/verify-provenance.py` exit 0
3. `python3 scripts/verify-name-policy.py --strict` exit 0
4. `gitleaks detect --no-banner --redact` exit 1: 35 findings in history (generic-api-key 33, mostly protocol/profiles, sdk-typescript/protocol, docs/development, docs/workspace-planning, protocol/tests and tools; src/application 2). Redacted report kept only in session scratch.
5. `gitleaks detect --no-banner --no-git --redact` exit 1: 25 findings in the tree (generic-api-key 23; private-key 2: scripts/test_finalize_container_runtime_evidence.py and an ignored scripts/__pycache__ file). Likely fixtures and hashes; not triaged. Secrets-scan DoD stays unticked (M00-T05).

Read and confirmed by the worker:
6. `hub/src/import/source_db/source.rs:191` test asserts the source session SQL holds "REPEATABLE READ, READ ONLY".
7. `hub/src/api/server.rs:101` `HUB_SYNC_PROFILE_ID` = hub-sync-v1@1.3.0; `:106` `HUB_HTTP_PROFILE_ID` = hub-http-v1@1.3.0.
8. Lab transfer records exist: `$TESLATLAS_LAB/v7/G2-4/M2-prep/integration/E/TRANSFER.md` (accepted Part E, M2P-32), `K/TRANSFER.md` (M2P-40), `S/TRANSFER.md` (M2P-50), `M4/TRANSFER.md` (accepted Part M snapshot, 50 lines); each has `transferred.sha256`.
9. `docs/development/MASTER_PLAN.md:514` Targets table signed by G (S2b, 2026-10-10).

Not run (heavy or out of a plan worker's remit): cargo check, clippy, test, audit, protocol `tools/check`, SDK `npm test`, HA pytest. These stay unticked in M00.
