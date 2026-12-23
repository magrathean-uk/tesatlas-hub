# Brief M05-T08 - dirty-side sheet addenda for the M05-T06 comparison findings (M05-T08; DEC-047)

## Context
- Placement: the workspace checkout, in place. LAB is `/Volumes/4TB/dev/lab/teslatlas-v7`. Hub is `/Users/owner/dev/source/teslatlas-service/hub`, read-only at commit eefa1b1 (`git -C ... show eefa1b1:<path>`).
- Criteria: the block "### M05-T08" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M05-independence.md`; DEC-047 and DEC-046. Use M05-T02's rules for sheets in `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M05-T02.md` (sections, Kept names, no code).
- Inputs:
  - the four findings files `.plan/work/REV-M05-R5B-X/findings.md`, `REV-M05-R5B-O/findings.md`, `REV-M05-R912-X/findings.md` and `REV-M05-R912-O/findings.md`;
  - the existing sheets and `INDEX.md` in `LAB/v7/independence/cleanroom/sheets/` as format examples.

  The source-project copies are gone. Do not fetch them; the findings give the upstream locations you need.

## Task
1. `5-c3-items.md`:
   - C3-T1: the provider secret-scrub fixture gets an independently chosen firmware-version value and a neutral car name, and the scrub scenario is unchanged. Do not state the current or upstream value.
   - C3-12: the stream fuse comment states the Hub's own rule, in the Hub's words.
2. `12-charger-type.md`:
   - R12-1: specify the Hub's own charger-type rule for an imported charging session. Start from the existing clean replacement (C2), and say whether it is wired in or superseded.
   - Settle the NULL-column fallbacks (R12-2 may stay as SAME-FACTS) and one sample ordering for both callers.
   - List the tests by behaviour: power, missing type, competing types, ordering.
   - R12-3: the efficiency comment states the data-format fact with no source-project citation.
3. Run both checkers the way their evidence files show. Every raw hit is fixed or triaged in `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T08/evidence.md`, one line each. Add both rows to `INDEX.md`, with the recommended order: first in M05-T03's sequence, since each is small.

## Constraints
- Write only the sheets directory and `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T08/`. No code, no builds, no git writes. Quote no code.

## Done when
- Both sheets exist, both checkers are clean after triage, `INDEX.md` is updated, and the RESULT lists each sheet's sha256.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M05-T08

## RESULT M05-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M05-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
