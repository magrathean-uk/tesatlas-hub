# Brief REV2-CX-M08-T25 - the one yes or no after the repair of the Start preflight

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `8ccecbd2` (branch `task/M08-T25-start-preflight`). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your first review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T25/findings.md` (reviewed 94f89fa4; changes required: B1, B2, notes N1 and N2). The lead's rulings, six points: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/repair.md`; they also narrow the contract of `preflight` (point 4), which is the standard now: it answers whether the service would start and collect, keeps every state the app names with its words, refuses what stops the service's own start before its listener when bounded reads can show it, and promises nothing else. The repair's commits: 56f7312f (one credential decision for `doctor` and Start), a23a290a (Start reads through the live read-only reader, no whole-file hash; a test-only read probe), f9c77df8 (the idle rule reads no whole store), b0a70d3f (Start refuses what stops the service's start; the clock before 1970), 8ccecbd2 (stored-state tests). 1c985f12 only merges main, which brought app test changes; it is not part of the question. The writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/repair-notes.md`.
- The writer states: inside the staging folder and the import spool the leftovers themselves are not checked, only that the folders can be listed as the start needs; pack opens inside `src/sync/hub_pack` are not counted by the probe and no Start path reaches them; the idle rule is shared with the service's own idle start, so a never-configured store that fails only `quick_check` or a pack hash now starts idle instead of being refused.
- Reported executing results at 8ccecbd2: `cargo check --locked --all-targets`; lib tests `preflight` 19, `macos_launch_agent` 73, `production_start_admission` 3, `diagnostics` 27, `doctor` 18, all passed; Clippy with -D warnings; the four repository gates.

## Task
Judge only the repair against the first review and the rulings. Answer yes or no.
1. The whole-file hash (point 1): does Start's verb now read through the live read-only reader on every branch, its set-up marker prefix included, with no read of the whole database file and no pack opened? Is that reader sound for this verb with the service stopped and with it running (what it does to the write-ahead log and its index, whether it can write into the data folder, what happens under a concurrent write)? Do `doctor`, backup, restore and repair keep the full fingerprint and the whole-store check?
2. The idle path (point 2) and its stated side effect on the service's own idle start: is the decision made on bounded reads, and can admitting a never-configured store with damage elsewhere lose anything or start anything that the old refusal prevented?
3. The contract (point 4): does every named state keep its answer, code and words, the clock before 1970 in both branches included? Does `preflight` refuse a staging folder or an import spool exactly when the service's start would stop on it, and never where the service would start? Is the notes' list of refusals that are gone complete against your first review?
4. One credential decision (point 5): do `inspect_hub` and Start call the same function, with the doctor's behaviour unchanged?
5. The tests (point 6): do the acceptance tests drive the verb's own function, do the probes sit at every pack open and whole-file read a Start path could reach (check the writer's claim about `src/sync/hub_pack`), and can the zero-read assertions and the stored-state tests fail for their faults? Do the probe lines compile to nothing outside tests?
6. Did the repair change behaviour outside the rulings?

Blocking means: a ruling is not met; the verb still reads the whole file or opens a pack; a named state changed its answer or words; the live reader can damage or block the store; a state is admitted that can lose a login or let a wrong login collect. Anything else is a note, three at most, each with path:line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M08-T25/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this change.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 8ccecbd2`.
