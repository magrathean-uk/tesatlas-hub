## RESULT M07-T03
status: partial
summary: Profile migration implemented. Both suites fail only the frozen package inventory; the necessary three-file scope extension awaits approval. Evidence: .plan/work/M07-T03/evidence.md.
changes: README.md
compatibility/hub.json
custom_components/teslatlas_hub/current_hub_client.py
docs/reference/product-versioning.md
docs/reference/protocol-readiness.md
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/SHA256SUMS
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/auth.schema.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/cases.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/cursor.schema.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/discovery.schema.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/errors.schema.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/charge-samples.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/charge.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/charges.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/claim.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/current.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/discovery-unsigned.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/discovery.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/drive.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/drives.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/error-charge-not-found.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/error-drive-not-found.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/health.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/invitation.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/positions.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/ready.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/rotate-max-lifetime.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/rotation-grace.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/sync-schema-2-2-noop-unavailable.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/examples/vehicles.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/field-semantics.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/openapi.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/profile.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/resources.schema.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/rotation-grace.schema.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/sync-regression.json
custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/sync.schema.json
.plan/work/M07-T03/evidence.md
.plan/work/M07-T03/notes.md
.plan/work/M07-T03/test_served_profile.py
.plan/work/M07-T03/contract-check.log
.plan/work/M07-T03/suite.log
.plan/work/M07-T03/floor.log
.plan/work/M07-T03/ruff.log
verification: uv run --locked pytest: FAIL; uv run --locked --no-default-groups --group floor pytest: FAIL; each 331 passed, 2 skipped, 1 inventory failure. uv run --locked ruff check .: PASS. Additional contract checks: 15 PASS. Bundle equality, checksums and receipt paths: PASS.
risks: No live-Hub acceptance. Storage doctor reported existing warnings; no repairs. run-job unavailable in sandbox; checks ran in foreground.
questions_for_g: Allow inventory updates in tools/matrix_contract.py, tools/ha-runtime-v1.schema.json and tests/test_matrix_live.py?
### Findings
compatibility/hub.json: revision/hash updated to 1.3.0; existing local evidence receipt replaces historical acceptance claims.
custom_components/teslatlas_hub/current_hub_client.py: profile constants updated; canonical fields preferred with alias fallback.
README.md: current binding updated to 1.3.0.
docs/reference/product-versioning.md: profile identity and evidence scope updated.
docs/reference/protocol-readiness.md: bundle link/hash, canonical fields, aliases and verification boundary updated.
dispatch: committed a99089f on task/M07-T03-served-profile (37 paths: README.md, compatibility/hub.json, custom_components/teslatlas_hub/current_hub_client.py, docs/reference/product-versioning.md, docs/reference/protocol-readiness.md, custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/SHA256SUMS, custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/auth.schema.json, custom_components/teslatlas_hub/profile/hub-http-v1/1.3.0/cases.json, ...)
