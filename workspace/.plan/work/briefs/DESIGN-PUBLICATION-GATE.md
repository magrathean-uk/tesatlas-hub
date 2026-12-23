# Brief DESIGN-PUBLICATION-GATE - the hand-back publication holds the gate only to swap, and holes are recorded

<task>
Read-only design. Diagnosis: /Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/diagnosis.md (fixes F2 and F5). On G's Hub the hand-back publication after a service start or window close holds the publication gate for its whole run, 32 to 52 minutes (resume pending import publications, open or convert the kept base, plan and publish the 1.4 head: `src/runtime/operator/authority.rs:669-720`, `src/import/source_db/importer/physical_kept.rs:548` onwards). A separate change (COLLECT-GATE, branch task/COLLECT-GATE-cg) stops poll ticks from waiting on the gate for their commits, but every other gate user still waits. And the hand-back of a window with a local stall recorded no gap (window seq 20 reported `gaps: []` over a 34-minute stall). One outcome: a design note that (F2) lets the publication do its decoding, conversion and planning without the gate and take it only for a short final step that rechecks what it planned against (stale plan refused and redone, never a mixed head), and (F5) makes a hand-back record a gap for any stretch of the window where a local block meant nothing was committed; each split into serial tasks of one observable outcome, with files, tests, crash points and what the #60 import publication and the drive-repair layer (M03-T27b/c, binding heads to `L`) need from it.
</task>

<rules>
Read hub code with `git -C /Users/owner/dev/source/teslatlas-service/hub show <ref>:<path>` and `git grep` on main and on task/COLLECT-GATE-cg, task/M03-T27b-t27b (never check out or build). No Hub, service, network or Keychain access. You may use up to three Haiku Explore subagents. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-PUBLICATION-GATE/design.md. End with the RESULT block, at most 8 lines: the tasks in order, each with its model (Sonnet or Opus) and whether it is Tier A.
</output>
