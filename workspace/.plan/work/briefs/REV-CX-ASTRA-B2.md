# Brief REV-CX-ASTRA-B2 - review of the hand-made parts of the batch 2 intake

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, branch `task/ASTRA-B2-INT-astra-b2` frozen at `7d90afd2` (base `task/M09-T12-fleet-app`). Read with `git show`, `git diff`, `git grep`; do not check out, switch branches or build anything (the owner's Mac is busy; no cargo).
- The branch merges 28 reviewed pull requests. Only the parts a person wrote at intake need your review:
  1. `32691fc0` fix(sync): release the head snapshot before the physical pack checks (Astra P09-F02), after merge of #62 `c560e3c2`.
  2. `426d73f4` fix(coverage): leave the backup's stop out of restored gaps after a deferred seal (Astra P06-F09), after merge of #108 `f0c50813`.
  3. The conflict resolution in merge `be09f211` (#107 onto #96, `drive_requests` in `src/collection/collector/tick.rs`): does it keep both intents?
  4. `7d90afd2` docs(collector): the configuration guide now says an offline software install keeps being read.
- The readers' notes that named each change: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/part-06.md`, `part-09.md`, `part-04.md`; the integration log: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/integration.md`.

## Task
For each of the four: is it correct, does it do exactly what the reader named and no more, and does the merge resolution lose either side's behaviour? Report every defect once with file, line and a concrete failure (state, event, wrong outcome). Correctness only, no style.

## Output
`/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-ASTRA-B2/findings.md`: verdict `approve` or `changes required`, then the findings.
