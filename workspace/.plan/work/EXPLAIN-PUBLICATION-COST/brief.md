# Brief EXPLAIN-PUBLICATION-COST - why the Hub is busy for ten minutes at every start and at a hand-back publication

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Your working directory is a read-only checkout of 172de47, the commit of the build installed on the owner's Mac (before the rename, so the old product name appears in its paths; that is expected).
- Observed on the owner's Mac on <date> (times GMT). The installed Hub collects in signed four-hour windows. Its store is `hub.sqlite`, 2,131 MB (545,539 pages of 4 KiB): the table `import_projection_state_rows` takes 1,207 MB and its automatic index 752 MB, `materialised_positions` 52 MB, `lifecycle_open_rows` 51 MB; an import of the owner's history ran on this Hub when it was set up. Three busy periods were seen:
  1. Window 9 opened at 09:48:23, after the first window in which the Hub recorded <real drives recorded in the window>. From then until 10:00:02 the service ran at about 50% of one core (peaks near 90%) and its footprint rose from 67 MiB to a peak of 250 MiB; at 10:00:02 it logged `handback publication of the 1.4 head vehicle_id=... outcome=Published(Rotation)`; from 10:02 it was back at 0.5% and 15.7 MiB. The start line of that run said `packs=1580`; the next start said `packs=2660`.
  2. After a restart of the Mac the service started at 11:06:07, logged `Hub serve starting ... window=Closed resumed=ClosedAtStart(Reboot)` and `physical 1.4 head refused: it was planned with other coverage than the vehicle's; a handback or the next import plans it again`, and was busy until the owner quit it at 11:07:05.
  3. Started again at 11:27:48 (same two log lines, `resumed=Closed`), it ran at 60 to 95% of one core for about nine minutes with a footprint of 16 to 31 MiB and then went idle. A process sample in that period showed its busy thread in `pread` and in SQLite's `checkTreePage`, which is the integrity check walking every page of the store.
  No backup has run; there was no live-stream session and no request to Tesla in any of the three periods. Samples of period 1: `~/dev/machine/records/teslatlas/hub-evidence/M04-T04/measure-window-09/samples.jsonl` (CPU and footprint every 10 s; read it, do not copy it).
- The signed targets allow 200 MiB steady and 1 GiB peak during import, preparation or backup, with working memory bounded as history grows, and at most 1% of one core over an idle hour. So the figures are inside the targets today; the question is what they grow with, and whether ten minutes of one core at every start is needed, because this is the owner's working Mac and a start follows every restart, update and crash.

## Task
Answer from the code at this commit, with path:line for each claim:
1. The check at start: where the service runs an integrity check of the store (which pragma, on which connection), on which occasions (every start, every window open, before a publication, after an unclean stop only), what it does with the result, and whether the service serves the phone and the operator channel while it runs.
2. The hand-back publication: what triggers `handback publication of the 1.4 head`, what `Published(Rotation)` means against its other outcomes, what work it does step by step, and which steps read or rewrite existing packs or history rather than only what is new. Does period 1 also contain an integrity check, and what explains its 250 MiB peak and the 1,080 new packs?
3. What each cost grows with: the size of the store, the number of packs, the positions collected in the window, the number of cars. The owner's store is already 2.1 GB, almost all of it the import's per-row state table and its index: is that table still needed after an import has finished, and does anything read it at start?
4. Whether anything waits on either: the collector, the read API for the phone, the operator channel; which locks or gates are held and for how long at a time.
5. What is intended and what is more than needed: is a full integrity check on every start a deliberate safety rule (name the decision or comment if there is one), and what would a lighter rule lose (for example a quick check at start and the full check on a schedule, after an unclean stop, or before a backup)? Name the cheapest honest way to confirm the costs in the lab without the owner's data.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/EXPLAIN-PUBLICATION-COST/notes.md`, at most 120 lines, plain UK English, facts first, then one recommendation: leave as it is, measure first (say how), or change (say what, in one paragraph, without writing code).

## Constraints
- Read-only except that folder. No builds, no tests, no git writes, no network. Nothing touches the owner's installed Hub, its data folder or its service: do not open `~/Library/Application Support` at all. No Keychain access of any kind (never run `security`).
- Do not open TeslaMate's source code. No time estimates. UK English, no em dashes.

## Done when
- The five answers and the recommendation are in notes.md, and the RESULT repeats the recommendation in three lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT EXPLAIN-PUBLICATION-COST

## RESULT EXPLAIN-PUBLICATION-COST
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPLAIN-PUBLICATION-COST/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPLAIN-PUBLICATION-COST/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label EXPLAIN-PUBLICATION-COST -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
