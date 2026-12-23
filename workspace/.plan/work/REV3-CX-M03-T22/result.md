## RESULT REV3-CX-M03-T22
status: done
summary: verdict: approve
  reviewed: 208f606
  Yes: the older-handback retry case is closed. No new owner-facing fault identified in this step.
changes: .plan/work/REV3-CX-M03-T22/progress.md only
verification: PASS - frozen git show/git grep inspection; git diff --check 1d481b3..208f606. No builds or tests run.
risks: Inspection only; regression reviewed but not executed.
questions_for_g: none
### Findings
The retry holds the controller lock and returns before writing while Pending or Open (`hub/src/collection/window/controller.rs:694`). Startup also defers replay, preserving refusal of unreconciled heads. The regression covers both sessions across retry, restart and the later window's own close.
For the backlog: none identified.
