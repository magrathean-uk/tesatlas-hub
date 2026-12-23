## RESULT ASTRA-B2-P13
status: done
summary: Both part-13 pull requests should land as they are. #57 fixes a real false "imported" report when the 1.4 phone sync head is withheld. #80 fixes a real duplicate drive or charge when a short session sits inside an overlap, and keeps the owner's one-minute rule. Issues: #60 fix before 1.0, together with #99; #59 and #61 backlog. None of the code involved has changed on main since 0746980d, and no batch PR or Fleet file collides with either pull request.
changes: .plan/work/ASTRA-INTAKE/b2/part-13.md (workspace plan, outside this repo); .plan/work/ASTRA-B2-P13/progress.md
verification: none (read-only: git log/show/diff and gh reads only)
risks: #57 makes affected imports fail every time until the data changes. The trigger is rare: no position on either side, or a corrupt row. #80 removes already-published duplicate drives or charges on the next seam replan, which the owner's phone will see. #60 and #99 share a root cause and should be fixed in one change in physical_v3_admission.rs, a file #62 and #94 also edit.
questions_for_g: none (the three owner questions already have rulings in replies-given.md; drafts are in the file)
### Findings
| PR | severity (claimed / mine) | verdict | reason |
| --- | --- | --- | --- |
| #57 | high / medium | land | Exact guard `physical_stage.is_some() && physical_v3.is_none()` matches only the unplannable exit (src/import/source_db/importer/physical_route.rs:152-186); no run-time cost; Mac check: the app shows the failure, restarts the Hub and retires the recovery record |
| #80 | medium / medium | land | A short session no longer resets the sweep's running group end (src/import/source_db/seam.rs:488-503); grouping of long sessions is otherwise unchanged; nothing macOS-specific to check |
Issues: #59 low (claimed medium), backlog: CLI only and it fails closed. #60 medium, fix before 1.0: bind the 1.4 head to the legacy snapshot it was planned from. #61 low, backlog: no production caller. P13-F06 was not filed, so no disposition.
Questions: final report contents is the owner's call (draft: range and per-route counts, never places). The publication lock is a lead rule (keep it as it is). The overlap threshold is already decided (#80 follows it).
