## RESULT M07-T03
status: done
summary: Completed the approved 32-to-64 inventory repair on a99089f. Full verification passes. Changes remain uncommitted for dispatch.
changes: tools/matrix_contract.py; tools/ha-runtime-v1.schema.json; tests/test_matrix_live.py. Updated .plan/work/M07-T03/{notes.md,evidence.md,verify-r2.log,contract-check-r2.log}.
verification: uv run --locked pytest PASS (332 passed, 2 skipped); uv run --locked --no-default-groups --group floor pytest PASS (332 passed, 2 skipped); uv run --locked ruff check . PASS. Published-profile checks: 15 passed. Bundle equality, checksums and git diff --check PASS.
risks: Local synthetic verification only; opt-in live-Hub tests skipped. Required storage diagnostic reports an unresolved lifecycle lock; no repairs made.
questions_for_g: none
### Findings

- compatibility/hub.json: 1.3.0 revision, matching hash and existing receipt path.
- custom_components/teslatlas_hub/current_hub_client.py: 1.3.0 identity/hash, discovery validation and canonical fields with alias fallback.
- README.md: 1.3.0 binding and local verification scope.
- docs/reference/product-versioning.md: 1.3.0 contract identity and evidence scope.
- docs/reference/protocol-readiness.md: 1.3.0 bundle link/hash and contract handling.
- Bundle matches hub@1a5eeb8 exactly. Retired 1.0.0 bundle retained.
- Evidence: /Users/owner/dev/source/teslatlas-service/.plan/work/M07-T03/evidence.md
dispatch: committed 63c764b on task/M07-T03-served-profile (3 paths: tests/test_matrix_live.py, tools/ha-runtime-v1.schema.json, tools/matrix_contract.py)
