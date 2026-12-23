# Brief M08-T20 - design note: what a publication and the store cost with an imported history, and what to change

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `0746980d` (main). Read with `git show` and `git grep`; do not check out or switch branches. No builds, no tests.
- The task and its acceptance: the block `### M08-T20` in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M08-beta-acceptance.md` (it holds the figures of the owner's store: a 21 GB data folder, 19 GB of packs in 2,660 files, a 2.1 GB `hub.sqlite` of which 1.2 GB is the import's per-row state table and 0.75 GB its automatic index; every rotation writes a complete new head and keeps the prior one for 24 hours).
- Inputs to read: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T19/notes.md` and `measure.md` (lab figures: a hand-back with nothing new now costs 0.02 to 0.04 CPU seconds at every size; one new drive on 1,000,000 positions still costs about 22 CPU seconds, because the whole head is rewritten); `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T22/notes.md` (what runs before the listener opens); your own analysis `/Users/owner/dev/source/teslatlas-service/.plan/work/INV-M08-T17-PACKBYTES/findings.md` (section 2: a real rotation rebuilds the complete head and every chunk gets a new identity; the 1.4 route's delta and rebase rules; the byte comparison of the updates-only publication); the backlog entries HUB-LEGACY-PACK-DIGEST, HUB-UPDATES-LOGICAL-NOOP, HUB-BACKUP-STAGING-SPACE and HUB-START-DEVICE-FLUSH in `/Users/owner/dev/source/teslatlas-service/.plan/BACKLOG.md`; the protocol profiles under `protocol/profiles/hub-sync-v1/` (what a phone accepts today).
- Constraints of the product: the Hub runs alone on the owner's Mac; packs are immutable files addressed by their digest, and existing packs stay byte for byte; a migration that rewrites the 19 GB is acceptable only if the note shows that it pays for itself; the phone app's source is not in this repository and its work is parked, so say in contract terms what the app would have to change, and prefer routes on which a 1.4 phone keeps working unchanged; the source application's code is not opened.

## Task
Write the design note, at most 150 lines, with file and line for every statement about today's code, and "read" or "inferred" on each:
1. Where the cost comes from today: what a rotation with one new drive reads, writes and keeps on the Hub (CPU, disk, peak memory where the code shows it); what a paired 1.4 phone downloads in each case (immediate delta, rebase, full replacement); how long prior heads stay and what removes them; what the import's per-row state table and its automatic index are used for once the import has finished.
2. Options, each with: the change to the pack or manifest format or to the protocol (none, additive, a new profile); what a 1.4 phone sees; the migration of an existing store (none, lazy, one-time) and its cost on the owner's store; the Hub's cost per rotation afterwards as a function of what is new; risks (integrity, recovery after an interrupted publication, backup and restore); the size of the work in tasks. At least these: (a) chunks whose rows did not change keep their identity and their file across rotations (say exactly what binds a chunk to a snapshot today and where that binding could live instead); (b) a head that refers to the prior head's chunks plus new ones; (c) prior heads kept for a shorter time or within a size bound; (d) the per-row state table dropped, compacted or moved after an import; (e) the cheapest first step that halves the disk use without any format change.
3. What still runs before the service's listener opens at 0746980d (the lifetime lock's device flush that the outside review's first batch added included), what each step's cost is bound to, and whether any of it should move behind the opening.
4. Backups: what a backup stages and why it needs about 2.75 times the store's size in the temp folder; the smallest change that bounds it.
5. Recommendation: an ordered list of steps, each one a task with its acceptance in one or two lines; the first step must be safe for 1.0 without any change of the phone app. Then one paragraph for the owner in plain words: what he would notice before and after (disk use, the time after a drive, what the phone downloads).

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T20/design.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`). Do not open the owner's data folder: the figures above are enough.

## Done when
- The summary starts with `verdict: design written`, then `read: 0746980d`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M08-T20

## RESULT M08-T20
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T20/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T20/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M08-T20 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
