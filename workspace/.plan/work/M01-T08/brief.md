# Brief M01-T08 - M01-T08 round 3: case-aware path arguments (manager rulings after two reviews)

## Context
- Earlier briefs: `.plan/work/briefs/M01-T08.md` and `M01-T08-r2.md`. Their constraints still apply.
- Final review: `.plan/work/REV-M01-T08/result-r2.md` (changes-required: C4 to C6; C7 is accepted residual risk under DEC-012).
- There is no third review. The manager accepts this round on the selftest and the four clean audits, so every case must be real.

## Manager rulings (DEC-016)
1. Case-insensitive matching applies to every argument of every command, including option values such as `--iglob`, `-iname`, `-ipath`, `--rawfile`, `--slurpfile`, `env -C`, `git -C` and `cd` operands. The one exception is the arguments of known prose options, which keep case-sensitive matching: `git commit -m` and `--message`, `git tag -m`, `echo`, `printf`, and heredoc bodies that a command only writes to a file. Directory-valued options (`env -C`, `git -C`, `-C` of make or tar) also update the tracked cwd.
2. Add selftest cases: C4 (`rg --iglob U`, `find -iname U -exec cat`), C5 (`jq --rawfile v U`), C6 (`env -C U cat file`), each expected to produce a hit, plus one prose control (`git commit -m` with U) expected to pass. U stands for an uppercase fenced word in a synthetic log, as in the review.
3. If the wider matching adds hits in the E, K, S or M logs, classify each with the phase-1 classes, add exact entries to the dispositions file, and list them. Any possible read stops the task and is reported.

## Done when
- `part-check.sh selftest` passes with all earlier cases plus the new ones.
- `PART_CHECK_AUDIT_ONLY=1 part-check.sh` passes for each of E, K, S and M with 0 open hits.
- The RESULT gives the new runner and dispositions hashes and the new hits per part with their classes.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M01-T08

## RESULT M01-T08
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T08/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
