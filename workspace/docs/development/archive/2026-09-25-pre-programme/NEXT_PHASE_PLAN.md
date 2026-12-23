# Next phase — rebuild only when requested

Updated 2026-09-22. No implementation or monitoring task is active. The current
durable deliverable is the six published source repositories; local runtimes,
artifacts, receipts and VMs were intentionally removed.

A future Mac run should begin from the verified `main` heads, create a fresh isolated
build/runtime area, rebuild all affected products, run focused and full acceptance,
and record new artifact identities. Old reports may guide coverage, but deleted
receipts and paths must not be presented as current evidence.

Packaging, distribution, real Tesla validation, public ingress, Intel/Azure/other
platforms and Viewer require a separately authorized plan. App v7 work in `app/`
is authorized and active (owner decision, 2026-09-24).
