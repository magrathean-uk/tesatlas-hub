## RESULT REV-CX-M08-T37
status: done
summary: Review complete at 3305c522. Verdict: changes required. Full evidence in .plan/work/REV-CX-M08-T37/findings.md.
changes: .plan/work/REV-CX-M08-T37/findings.md; .plan/work/REV-CX-M08-T37/progress.md
verification: Frozen git show/diff/grep inspection complete; git diff --check passed. No builds, executable tests or live commands.
risks: Findings are source-derived; runtime behaviour was not exercised.
questions_for_g: none

### Findings

- P1: `hub/src/application/main/control.rs:133` permits seven unauthorised actions. Inside an open Legacy window, `control unlock --confirm` sends a door-unlock command.
- P1: `hub/src/api/owner_api.rs:396` accepts a reflected short credential as wake state; `hub/src/application/main/control.rs:210` prints it in JSON output.
- P2: `hub/src/collection/collector/fleet_setup.rs:1468` reports lost or malformed responses as provider rejection even when the command executed. This contradicts `hub/docs/guides/cli.md:114` and omits the ambiguous-outcome warning.

No additional Fleet, closed-window or initial audit-receipt bypass found.
