# Brief REV-CX-COLLECT-GATE - review: a poll tick commits without waiting for the publication gate

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Branch task/COLLECT-GATE-cg frozen at 20c9b95b; the change is `git diff db395b0f..20c9b95b` (src/collection/collector/tick.rs and tests). Brief: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/COLLECT-GATE.md. Diagnosis it acts on: /Users/owner/dev/source/teslatlas-service/.plan/work/INTAKE-LAG/diagnosis.md (F1). Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/COLLECT-GATE/notes.md. The lead's lane passed check, clippy and the filters collect_gate_ 5, c9_ 148, live_delta_ 5, handback 58, tick 42, intake_latency 9, p3bf2 38.
Read with git show, git diff and git grep. Do not check out, switch branches or build.

Correctness and fence only, no style. Report P1 and P2 defects with file, line and a concrete failure. Answer in particular:
1. With the gate held by a hand-back publication, can a tick's commit now interleave with that publication so that a published head, the sync mutations it carries, or the export outbox is inconsistent or double-published?
2. Is every compatibility publication deferred by a busy gate run exactly once later, including across a restart between commit and publication?
3. The author notes that discovery and Hub-event rows now commit without the gate while a hand-back holds it: is anything the hand-back reads under the gate changed underneath it?

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-COLLECT-GATE/findings.md with verdict approve or changes required.
