# Brief ARCH-M01-T05 - why the E, K, S and M admission does not compile, and how to admit them

## Context
- Placement: read-only. Workspace: `/Users/owner/dev/source/teslatlas-service`. Hub main: its `hub/` checkout at fdf932b. The admission branch `task/M01-T05-admit-ekms` is at 3ed2c15, reviewed and approved but not merged. Its worktree is `/Volumes/4TB/dev/worktrees/hub/M01-T05`.
- Integration candidate: `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2demo`, a full hub tree in which E, K, S and M were accepted. Manifest of the 66 admitted files: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/integration/admitted-M01.sha256`.
- Failure: `.plan/work/M01-T05/verify.log` (cargo check, Rust 1.98.1). There are 37 errors, mainly unresolved `crate::db::{FleetTokenStore, LegacyOwnerTokenStore}` and `crate::source_token_envelope::MAX_SOURCE_TOKEN_CIPHERTEXT_BYTES`, in `src/auth/credentials.rs`, `fleet_credentials.rs`, `runtime/diagnostics.rs` and others.
- Orchestrator's measurement: 760 shared source files; 83 differ between m2demo and hub main. 37 of those are admitted, and 46 differ outside the admission. 30 files exist only in m2demo, 29 of them admitted. The file lists are `.plan/work/M01-T05/hub-files.txt` and `m2demo-files.txt`.
- Plan context: M01 header and blocks T05, T06 and T07 in `.plan/milestones/M01-goal2-parts.md`; the clean-room rule in `.plan/ARCHITECTURE.md` Conventions; `.plan/work/INV-goal2-parts/result.md`; the lab rulings file `v7/G2-4/M2-prep/coordinator-rulings-m2prep-20261027.md` (search integration, transfer, m2base, m2demo, PRIST); and the V1 records (`.plan/work/PREP-M01-T02/`).

## Task
1. Classify each of the 46 differing files. What is the m2demo version relative to hub main? Possible classes:
   - a clean-room stub that replaces removed code (marker such as `C10_UNAVAILABLE_*`);
   - a base change made in the lab before the parts (name which step and ruling);
   - a part dependency the transfers missed;
   - something else.
   
   Give evidence by path, line and marker counts. Quote no code.
2. Find the cause of the compile errors: which non-admitted hub files reference names the admitted files moved or removed, and why.
3. Propose the admission approach. Options to weigh:
   - (a) widen the admission to a consistent closure, listing the extra files and whether each is reviewed;
   - (b) admit E, K, S and M together with V1 and V2 in M01-T06, at the point where the tree is consistent;
   - (c) adapt the non-admitted hub files with shims or re-exports so the admitted files stay byte-identical;
   - (d) anything better.
   
   For each, state compile feasibility, clean-room impact (does any option bring dirty code into, or remove working code from, hub before its rewrite lands?), reviewability, and what happens to hub's behaviour between admissions.
4. Recommend one option, with an ordered task list for the plan (ids, files, verify commands).

## Constraints
- Read-only everywhere except `/Users/owner/dev/source/teslatlas-service/.plan/work/ARCH-M01-T05/`. No builds and no git writes; cheap commands only (`git diff --stat`, `diff -q`, `rg -c`, `shasum`).
- Quote no code; cite paths, lines and counts. Mark inference as inferred.

## Done when
- `/Users/owner/dev/source/teslatlas-service/.plan/work/ARCH-M01-T05/analysis.md` (200 lines max) covers items 1 to 4.
- The RESULT gives the class counts, the cause in two lines, the recommendation and any question only G can answer.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT ARCH-M01-T05

## RESULT ARCH-M01-T05
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/ARCH-M01-T05/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
