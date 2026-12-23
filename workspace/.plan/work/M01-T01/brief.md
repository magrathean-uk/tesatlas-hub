# Brief M01-T01 - per-part runner, round 3 (manager rulings after two reviews)

## Context
- Round 1 and 2 briefs: `.plan/work/briefs/M01-T01.md` and `M01-T01-r2.md`. Their constraints still apply. You revise your own two lab files in place.
- Final review: `.plan/work/REV-M01-T01/result.md` (round 2, changes-required). Round 1 is in `result-r1.md`.
- There is no third review. The manager accepts this round on the selftest below, so every case must be real.

## Manager rulings
1. Close the cheap misses:
   - normalise `./` and `../` in every path, including tool `Read` paths;
   - track `cd` within a command sequence and resolve relative operands;
   - decode ANSI-C quoting;
   - use quote-aware record boundaries (no truncation at marker-shaped lines);
   - audit `parsed_cmd` read and search paths, and reconcile hit identities with the cross-check;
   - count Codex `spawn_agent` (and Claude `Task` or `Agent`) calls as hits;
   - in `find`, treat every search root as read when the expression has a read action (`-exec`, `-execdir`, `-ok`, or output piped or passed to a reader), unless the whole expression provably excludes the fenced path; track negation parity;
   - keep the enclosing argv across command and process substitution;
   - import the shared auditor with `python3 -I -B`.
2. Fail closed on anything else unresolvable: a read, search or Git object access whose target is built from variables, substitutions, `xargs` input, nested-shell positional arguments, interpreter string building or a constructed Git object path or pathspec. Each such record gets a separate class, `unverifiable`, which fails the part exactly like a hit, and the report lists it separately.
   - Interpreter code (Python heredocs and `-c`) keeps the text scan.
   - Interpreter file calls with a non-literal argument count as `unverifiable` where the parser can see them (`open(`, `Path(...)` reads, `os.walk`, `glob`, `subprocess` with a built argv).
   - Record the remaining interpreter gap in the checklist as an accepted residual risk.
3. Fix the checklist line about the M round-1 transcript: the original 184 records prefix the audited fix1 transcript.

## Task
1. Implement the rulings in `part-check.sh` and `part-checklist.md`.
2. Extend `part-check.sh selftest`:
   - Add every one of the 15 reviewer cases in REV-M01-T01 round 2 (including the multi-line truncation case and the Codex `spawn_agent` case), each with its expected class: `hit` or `unverifiable`.
   - Keep the 33 earlier cases.
   - Add one genuine `rg --glob '!...'` exclusion and one plain literal read of a non-fenced path. Both must pass.
3. Rerun the audit-only runs of E, K, S, M and V2. Record hits and unverifiable counts per part in `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T01/evidence.md` (round-3 section). They are expected to fail; M01-T08 will classify them.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T01/review-r2-answers.md`: one line per round-2 finding.

## Constraints
- Write only the two lab files, `part-check-logs/`, your own `mktemp -d` directory under `$TMPDIR` and `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T01/`.
- No cargo and no builds. Quote no removed code; never print secrets.

## Done when
- `bash -n "$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh" && "$TESLATLAS_LAB/v7/G2-4/M2-prep/part-check.sh" selftest` passes with all cases (33 old, 15 reviewer, 2 controls).
- The RESULT block gives the selftest count and the per-part hit and unverifiable counts.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M01-T01

## RESULT M01-T01
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M01-T01/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
