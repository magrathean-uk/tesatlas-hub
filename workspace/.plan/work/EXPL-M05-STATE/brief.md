# Brief EXPL-M05-STATE - explain one thing about the code

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub`. Placement: readonly (read-only by contract).
- Question: State of Hub milestone M05 (independence, own code) at hub main cf4b2e6, so the next tasks can be dispatched. Read the milestone file /Users/owner/dev/source/teslatlas-service/.plan/milestones/M05-independence.md (Definition of Done and the blocks M05-T03, M05-T04, M05-T05, M05-T07), the reports /Users/owner/dev/source/teslatlas-service/.plan/work/REV-M05-OWN/result.md (10 November) and /Users/owner/dev/source/teslatlas-service/.plan/work/M05-T04/result.md, and DEC-077 onwards in /Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md only where they name M05. Then, in this worktree, run the three light gates once each and report exit code and failing item names only: python3 scripts/verify-repository-layout.py, python3 scripts/verify-provenance.py, python3 scripts/verify-name-policy.py --strict (no cargo, no builds). Answer in at most 40 lines: (1) for M05-T03, which areas the 10 November own-code check covered and at which commit, what its verdict was, and exactly what is left to check at cf4b2e6 (areas, files changed since that commit in those areas: use git diff --stat between the two commits limited to the area paths); (2) for M05-T04, whether part 1 and part 2 are on main, whether the three name-policy and layout failures it reported still fail at cf4b2e6, which task owns each, and what the final residue sweep still has to do now that M06-T02 is done or not (say which); (3) each unticked Definition of Done line of M05 with what would tick it; (4) a ready-to-paste NOTES paragraph for dispatching what is left of M05-T03 and of M05-T04 (two paragraphs), each naming files, the verify and a stop rule. No TeslaMate source is opened (DEC-070).
- Starting points: the module map in `.plan/ARCHITECTURE.md` and the milestone files in `.plan/milestones/`.
- Paths below are relative to your working directory.

## Task
Answer the question for an orchestrator who will not open the code.
1. Locate the relevant code with rg and targeted reads.
2. Give the direct answer first, then the supporting facts, each with `path:line`.
3. When the question asks for acceptance criteria or a verify command, draft them in the milestone format: binary criteria, `- verify: <command>`, `- files: <paths>`.
4. Say what you could not determine and which file or command would settle it.

## Constraints
- Read-only: never edit, create or delete files; no git command that writes.
- No code excerpt longer than 3 lines; cite paths and lines instead.
- At most 20 shell commands; no full builds, no dependency installs.
- Facts carry paths; mark inferences "inferred".
- Answer only this question; no refactoring advice unless it asks for it.

## Done when
- `### Findings` holds the answer on its first line, then the supporting facts with paths, then the unknowns.
- Every claim about behaviour cites a `path:line` or a command you ran.
- The RESULT block is at most 30 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT EXPL-M05-STATE

## RESULT EXPL-M05-STATE
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 30 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M05-STATE/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/EXPL-M05-STATE/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label EXPL-M05-STATE -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
