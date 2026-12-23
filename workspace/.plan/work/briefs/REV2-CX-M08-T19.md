# Brief REV2-CX-M08-T19 - the one yes or no after the repair of the cheaper hand-back publication

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `ac951d81` (branch `task/M08-T19-handback-cost`). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your first review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T19/findings.md` (reviewed 1597da78; changes required: B1, B2, S1 to S5, notes N1 to N3). The lead's rulings on it: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T19/repair.md`. Between 1597da78 and 68a3ef20 the lead only merged main and reworded one comment. The repair is `git diff 68a3ef20..ac951d81` (six commits: 6cf9abeb B1, c19cb0ec B2, ba5f1a33 S2, 695ed7c4 S5, 6bcc29ad and ac951d81 small fixes; 16 files). The writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T19/notes.md` (section 7 lists the checks a writing publication still makes), the lab figures: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T19/measure.md`.
- Rulings you judge against. B1: the one full integrity check of a run is made on the database the emission reads (the planned working stage, after its last write); no flag is carried from one file to another. B2: a pack that is decoded for the comparison or for context is authenticated in the same read, over the very bytes that are decoded. S2: the tests count at the real boundaries. S5: a failed preparation of the month's map keeps its retry on the early path, running the preparation alone. S1: no further removal; the remaining repeated checks are listed for a later design task. S3 and S4 are other tasks and not part of this change.
- Reported executing results at ac951d81: lib tests for `handback`, `physical_`, `seam`, `stage::`, `prepared_map`: 275 passed, none failed; Clippy with -D warnings; the four repository gates; the lab run at three sizes.

## Task
Judge only the repair against the first review and the rulings. Answer yes or no.
1. B1: is the check now made on the object that is consumed, after its last write, on every path that emits packs? Can the new test fail for the fault it names? Does the copy of the kept stage rest on anything other than its recorded logical digest and the check of the copy?
2. B2: is every pack that the comparison or the context copy decodes authenticated over the bytes of that same read, before any row of it is used? Is there a caller of the old reader left? The writer states one remaining place of the same pattern: candidate admission decodes each new pack a second time without checking that read against its digest (`src/sync/hub_pack/compression.rs:24`, then `:32-58`), and left it for a later task. Is that decode on a path where different bytes at the second read could change what is published or admitted? If yes, it is blocking here; if it only repeats a read of a pack this process has just written and verified, say so.
3. S5: on the early path with the preparation record missing, is the preparation run alone and can it leave the head, the recorded inputs or the next run's early answer wrong when it fails again or is interrupted? The writer says this path still copies and plans the kept stage: does that planning touch anything a plain early answer must not touch?
4. S2: do the counters sit at the real boundaries, and do the tests named for "exactly once" and for the damaged pack fail for their faults?
5. Did the repair change anything outside the rulings: the early answer's rule itself, the rebinding, what a published head contains, how the phone reads it, the schema?

Blocking means: a ruling is not met; the repair introduced a way to publish or admit rows that were not verified, or to lose the retry or the early answer's soundness. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T19/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: ac951d81`.
