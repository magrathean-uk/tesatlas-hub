## RESULT REV5-CX-M02-T21
status: done
summary:
verdict: approve
reviewed: f24614a
answer: yes
Both entry points refuse the specified replacement before initialisation.
Findings returned here because the sandbox prevents saving findings.md and progress.md.
changes: none
verification: PASS frozen HEAD and clean-tree checks; PASS git diff --check 56464d8...f24614a; source inspection only, no builds or tests
risks: read-only opening failures remain outside the new detection
questions_for_g: none
### Findings

No blocking findings.

The surviving keyring causes the schema-empty probe to return refusal at `hub/src/storage/setup_marker.rs:190`; the probe checks all three required SQLite properties at line 209.
Preflight calls this guard at `hub/src/application/main/dispatch.rs:1179`; direct Serve calls it at line 1321, immediately before initialisation.

The regression at `hub/tests/fresh_install_journey.rs:775` exercises both entry points and checks that the schema remains empty at line 783. Reverting the fix would fail this case through direct Serve.

Intact current and pre-marker catalogues remain startable: matching identities pass at `hub/src/storage/setup_marker.rs:141`, and intact configured pre-marker catalogues receive their marker at line 186.

No copied or adapted foreign code or new foreign attribution marker identified in the reviewed change. TeslaMate source was not opened.

### Backlog notes

1. Non-blocking - `hub/src/storage/setup_marker.rs:200`: read-only opening/query failures bypass detection; a hot rollback journal may permit subsequent writable recovery and initialisation. Follow-up: cover this case and refuse unresolved catalogue state beside a surviving keyring. Outside the DEC-121 verdict.
