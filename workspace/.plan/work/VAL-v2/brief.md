# Brief VAL-v2 - validate the plan (mode plan)

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service` (the private plan home). Placement: readonly (read-only sandbox, detached at the plan branch head).
- Plan branch: task/PLAN-v2-plan-v2.
- Plan files: `.plan/master-plan.md`, `.plan/ARCHITECTURE.md`, `.plan/milestones/*.md`, `.plan/STATE.md`, `.plan/DECISIONS.md`, `.plan/CLEANUP.md`, `.plan/BACKLOG.md`.
- Rules: `~/.claude/skills/plan/MANUAL.md` sections 1 and 8, and `~/.claude/skills/plan/DELEGATION.md`.
- Owner input: `.plan/work/PLAN-v2/product.md` and `.plan/work/PLAN-v2/answers.md` (done line, legacy-token rule, Goal 2 resumed and trimmed). Assessment: `.plan/work/assessment-hub.md`; slice evidence in `.plan/work/INV-*/` and `.plan/work/PLAN-v2/evidence.md`. These stay untracked until a checkpoint: read them from `/Users/owner/dev/source/teslatlas-service/<path>` when missing here.
- Code lives outside this repository. Every acceptance block names `- repo:`; `hub` is `/Users/owner/dev/source/teslatlas-service/hub` (public repo), `teslatlas-home-assistant` is `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant`, `workspace` is this worktree. Files globs and verify commands are relative to that repository's root: check them there, read-only.
- Repository conventions: AGENTS.md at the root.

## Task
Mode plan: critique master-plan.md, ARCHITECTURE.md and the milestones.
- Gaps: success criteria no milestone delivers, modules without an owner or verification command, overlapping ownership globs, tasks without "- verify:", "- files:" or "- repo:".
- Sequencing: M00 foundation first, dependencies before dependants, shared interfaces fixed before parallel tasks, the token guard before any live run.
- Definition of Done: every item binary and carrying a backticked command or "Review:"; items missing for a success criterion; commands that cannot run as written in their repository.
- Weights: integers summing to 100 and proportional to the work; no milestone without DoD items; they reflect the assessment (work it shows as done is ticked, not weighted as remaining; large gaps it names carry matching weight).
- Pre-ticked DoD items (mode reset): every ticked item ends with `(evidence: <command or path>)` and the evidence holds (open the path, rerun cheap read-only commands); a ticked item without evidence, or whose evidence fails, is a gap.
- Owner rules: the legacy-token rule is enforced in code and configuration with evidence, nothing is tagged, published, pushed or deployed to the VPS without G, the clean-room rule for Hub code holds, and no plan file quotes removed code.

## Constraints
- Read-only: never edit files, stage, commit, tag or change branches.
- Concrete only: every gap names a file and a fix in one or two lines.
- Skip any command that would write to tracked paths or build artefacts and say so; the sandbox blocks writes anyway.
- No new features or scope: judge against the stated scope of 100 percent only.

## Done when
- The RESULT `summary:` starts with two fixed lines, then up to 3 lines of findings:
  `summary:`
  `verdict: ready` or `verdict: gaps` (one of the two, nothing else on the line)
  `reviewed: <full sha from git rev-parse HEAD in your worktree>`
  merge.sh reads these two lines before it merges the plan branch.
- `### Findings` holds, in this order: numbered gaps (file, problem, concrete fix); sequencing risks; missing DoD items; the top 3 uncovered risks.
- The verdict is ready only when no gap blocks the plan gate.
- status is done whenever the validation itself completed, whatever the verdict. Use partial or blocked only when the validation could not be completed.
- The RESULT block is at most 80 lines.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT VAL-v2

## RESULT VAL-v2
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/VAL-v2/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
