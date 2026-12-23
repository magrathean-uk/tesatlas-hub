# M08-T25 (repair) - the Start preflight after its one review

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M08-T25; all eleven rules). Your worktree: `/Volumes/4TB/dev/worktrees/hub/M08-T25`, branch task/M08-T25-start-preflight, head 94f89fa4. First `git merge --no-ff --no-edit main` (main is 7a6e17b5: it adds only the silent app tests since your base). The first task note: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/start.md`; the first writer's notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/notes.md`. The one review by the other vendor: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M08-T25/findings.md` (verdict changes-required: B1, B2, two notes; read all of it, its path:line references are to 94f89fa4). It confirms that the credential decision is the doctor's on every stable state, that the answers' fields are unchanged, that no login can be lost and that the whole-store check stays in `doctor`, backup, restore and repair. This is the one repair; the reviewer then gives one yes or no against the rulings below.

The lead's rulings, each its own commit with its tests:

1. B1, the whole-file hash. With credentials present the verb still runs through `run_immutable_diagnostic`, which hashes every byte of the database when it opens the snapshot and again when it verifies it: two reads of the whole file on a store of 2.1 GB. Start's `preflight` must not read the whole file. Preferred: it reads through the store's live read-only reader (SQLite's own consistent snapshot), as the tests already do, if the code's own notes at the immutable wrapper give no reason against that for this verb. If they do: keep the immutable snapshot for this verb and replace the two hashes by a bounded proof that the file did not change during the read (file identity, size and modification time, the database header and the write-ahead log's header, read before and after), failing closed on any difference. Say which you chose and why. `doctor`, backup, restore and repair keep the full fingerprint.
2. B1, the idle path. `hub_is_never_configured` still runs `catalogue_check` for an existing catalogue without a set-up marker. It decides on the same bounded reads (no car, no published car, no login) and runs no whole-store check.
3. B1, the credential reads. The reads that grow with the length of the credential history (fences, refresh attempts, the pre-upgrade validation) are the same ones the service's own start makes; they stay, and no schema change is made here. List them in your notes with path:line for the storage design task.
4. B2, the contract. `preflight` answers one question: would the service start, and would it collect. So:
   a. Every state the app names keeps its answer, code and text: never configured, awaiting sign-in, an unusable key store, no login, a quarantined car, signed in, Tesla refused the login, stopped on the stored login, refresh outcome unknown, a refused Fleet pair, no configured car, a lost catalogue, and the clock before 1970 (both branches read the clock and refuse with the words they had before your first commit).
   b. Whatever makes the service's own start stop before its listener opens, and can be seen with bounded reads, makes `preflight` refuse: go through the table of what still runs before the listener in `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T22/notes.md` and, for each entry, either check it in read-only form (the reviewer's example, a staging folder that cannot be listed, belongs here if the service's start stops on it) or say in your notes why it cannot be checked without writing. A refusal that the old `preflight` had keeps its old words.
   c. Nothing else is promised. Damage that only a walk over the packs or a read of the history tables finds (an unreadable or missing pack, a wrong size, conflicting pack references, a damaged history table) is no longer found by Start. In your notes list each refusal that is gone, with path:line of where the old code raised it and where the owner now learns of it (readiness after the start, `doctor`, the diagnostics report, backup).
5. One credential decision. `selected_credentials_admitted` repeats the doctor's decision. Make it one function that both `inspect_hub` and `preflight` call; for that, and only that, you may edit `src/runtime/diagnostics.rs`. The doctor's behaviour and its tests are unchanged.
6. Tests at the real boundary. The acceptance tests drive the function the command-line verb itself runs, with its set-up marker prefix and its reader, not only the library helper. A test-only counter at each place a pack is opened and at each whole-file read shows zero for both branches and for the idle path with an existing catalogue; a swallowed open then fails the test too. Add stored-state tests for a pending and a blocked Owner slot and for a key store fault with a login present, through Start; a test for the clock before 1970 in both branches; and for each entry of 4b that you check, one test that refuses.

Limits: `src/application/main/dispatch.rs`, `src/application/main/macos_service.rs` (only the reader the verb uses), `src/platform/macos_launch_agent.rs`, `src/runtime/diagnostics.rs` (point 5 only) and their tests. A test-only counter in a storage file is allowed if it compiles to nothing outside tests. No schema change. Nothing in the app's Swift, the collector, Fleet, import or sync. If a ruling cannot be met inside these files, stop and say exactly what else would have to change.

Verify in one lane entry: `cargo check --locked --all-targets`; `cargo test --locked --lib preflight`, `macos_launch_agent`, `production_start_admission`, `diagnostics` and `doctor`; Clippy with `-D warnings`; all four gates. The guest run of Start on the 2.28 GB store is the lead's.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T25/repair-notes.md` (the choice of point 1, the lists of points 3, 4b and 4c). Done when: the six points hold at your final commit and the RESULT names it and the test for each point.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T25

## RESULT M08-T25
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T25/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M08-T25/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T25 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
