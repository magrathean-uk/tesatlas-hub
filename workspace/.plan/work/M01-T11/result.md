## RESULT M01-T11
status: partial
summary: Stage B compiles. CT53 passes. CT100(q), one Fleet ledger failure and evidence/scope gaps remain.
changes: Six persistent edits: credential_sign_in_service_tests.rs, credential_relocation_fixture_tests.rs, macos_launch_agent.rs, r78_service.rs, tests/r78_lifecycle.rs, tests/support/r78_recording.rs.
verification: Default and feature checks pass; retained tests 182/182; expected Release refusal recorded. All 15 control mutations restored and hash-checked.
risks: CT100(q) stopped after two approaches; Fleet and diagnostic ledger evidence missing; two feature warnings and parser control pending.
questions_for_g: Grant another CT100(q) approach and the three recorded edit extents? The brief’s two-approach rule and section 4/DEC-068 limits require these decisions.

### Findings

| Selection | Passed / failed / ignored |
|---|---:|
| b-bin | 8 / 1 / 0 |
| b-feature | 7 / 0 / 0 |
| a-lib | 23 / 0 / 0 |
| a-bin-all | 36 / 1 / 0 |
| v1 | 43 / 0 / 0 |
| c5 | 4 / 0 / 0 |
| ekm-ek | 19 / 0 / 0 |
| ekm-s | 31 / 0 / 0 |
| ekm-m | 24 / 0 / 0 |
| fleet | 29 / 0 / 0 |
| dep | 5 / 0 / 0 |
| d052 | 5 / 0 / 0 |
| r78 | 18 / 0 / 0 |
| doc | 4 / 0 / 0 |
| api-readiness | 4 / 0 / 0 |
| diagnostic-grant | 8 / 0 / 0 |
| ledger-platform | 2 / 1 / 0 |
| ledger-diagnostics | 7 / 0 / 0 |

Frozen failure: g24_m2_cli::ct100_q_partial_start_command.

Ledger failure: platform::macos_launch_agent::tests::fleet_unresolved_preflight_rejects_independent_credential_failures.

Named ledger entries pass 9/10 owned, from 47 total. C10_UNAVAILABLE_V2 sites are zero in all 21 scoped files.

Stage B totals: 13 modified, 6 added. This continuation: 6 modified, 0 added.

Six gaps remain:
- G-CT100-Q-HELPER-REAP
- G-FLEET-PREFLIGHT-WITNESS
- G-DIAGNOSTIC-FLEET-WITNESS
- G-DIAGNOSTIC-CONTROL-LEDGER
- G-FEATURE-LOGGING-IMPORT
- G-BEHAVIOUR-ORDINARY-PARSER

G-OWNER-VALUES remains an inherited expected gap. No active jobs or mutations remain.

[report.json](/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/complete/v2b/report.json) and [notes.md](/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/complete/v2b/notes.md).
