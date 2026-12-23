# Brief M01-T05 - admit parts E, K, S and M into hub

## Context
- Repository: `/Users/owner/dev/source/teslatlas-service/hub` (hub, public). You work in the task worktree on `task/M01-T05-admit-ekms`, placement branch.
- Criteria: the block "### M01-T05" under "## Acceptance criteria" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M01-goal2-parts.md`, plus that file's Goal and Definition of Done. Rulings: DEC-011, DEC-014, DEC-016 and DEC-019.
- Integration candidate: `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/integration/` (LABI below). Each accepted round has its own `transferred.sha256`: E, E2b, K, K2, S, S2, S3, S4 and M4.
- The admitted bytes live in the integration candidate mirror `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2demo` (MIR below, the hub root of the integration candidate; read-only; the orchestrator verified admitted-M01.sha256 against it, 66 of 66 OK). LABI holds the transfer records. `LABI/admitted-M01.sha256` already exists (sha256 51a56eb6a31e7b89d6e2a98256d2aaaacdb0b0a684ceccdee7ef2cf6002e93c3; 66 files: E 5, K 4, S 39, M 21) from the first launch, which stopped before copying because this brief left MIR out.
- The part checks already passed (`/Users/owner/dev/source/teslatlas-service/.plan/work/CHK-M01-parts/receipt.md`). Every admitted file was already reviewed in its part, so you are a mechanical integrator: copy files, write nothing new.
- Priority and lock: the dispatcher runs this job at nice 12; never call `nice` (the sandbox denies it). Build only through `CARGO_BUILD_JOBS=3 /Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh "$PWD" cargo check --locked`. On exit 75, `sleep 300` and retry, up to 12 times. Never kill anything or clear the lock.

## Task
1. Check that `LABI/admitted-M01.sha256` matches the union rule below (do not rewrite it if it matches). The rule:
   - for each part, take the latest accepted round's `transferred.sha256` (E: E and E2b; K: K and K2; S: S to S4; M: M4) and form the union;
   - if a path appears in more than one round, the later round wins;
   - write `LABI/admitted-M01.sha256` before any copy, with entries relative to the hub root.

   Then run `shasum -a 256 -c LABI/admitted-M01.sha256` from MIR's root. If any MIR file does not match, stop and report blocked.
2. Copy each admitted file from MIR into the worktree at the same relative path. Check every copied file against `admitted-M01.sha256` (`shasum -a 256 -c`, run from the worktree root).
3. Classify every new tracked file in `provenance-manifest.json` the way the file's existing entries do. If the classification is unclear, stop and report.
4. Commit one local commit per part batch (E, then K, then S, then M), with a pathspec only, a subject of at most 72 characters, and a body naming the proving test selection. Never push.
5. Run the verify: `shasum -a 256 -c LABI/admitted-M01.sha256` from the worktree root, then the cargo check above.

## Constraints
- Write only inside the worktree and `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M01-T05/`. Read only LABI, MIR and the worktree.
- Write no new code and fix nothing in the copied files. If the hub does not compile after admission, report blocked with the first errors; M01-T07 or a manager ruling takes it from there.
- Quote no code in reports. Never print secrets.

## Done when
- The verify passes on the final commit.
- The RESULT lists file counts per part, the four commit shas, the sha256 of `admitted-M01.sha256`, and the cargo check result.


## Round 3 (after the second launch)
- Your worktree already holds the 66 copied files and the `provenance-manifest.json` change, verified against the manifest and not yet committed. Re-check them with `shasum -a 256 -c` against `LABI/admitted-M01.sha256`, run from the worktree root.
- Make the four part commits (E, then K, then S, then M), with pathspecs only. Put `provenance-manifest.json` with the part whose new files it classifies, or in its own final commit if it spans parts.
- Skip the cargo check. Inside the Codex sandbox the routed environment reports internal mode, so the build wrapper refuses to run. The coordinator's merge runs `shasum -c` and `cargo check --locked` outside the sandbox.


## Round 4 (the pre-commit secrets scan refused the admission commit)
- dispatch.sh's commit of your 64 paths failed. The global pre-commit gitleaks hook flagged 33 `generic-api-key` findings: 31 in `tests/fixtures/credential-pre-upgrade-vectors.json` and 2 in `src/application/main/tests.rs` (lines 1993 and 1999).
- The vectors file is synthetic: `/Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2m/fixtures-provenance.json` says `synthetic_only: true` and records its sha256. Check that sha256 against the admitted file.
- Add `.gitleaks.toml` at the hub root. It extends the default rules (`[extend] useDefault = true`) and allowlists exactly that one file by an anchored path regex. Its description cites the provenance record.
- Look at the two `tests.rs` lines without printing their values. If they are test literals, add their two fingerprints (`src/application/main/tests.rs:generic-api-key:1993` and `:1999`) to `.gitleaksignore`, under the existing reviewed-fixtures comment. If either looks like a real credential, stop and report.
- Prove it: from the worktree root, `gitleaks dir . --redact --no-banner` reports no leaks. Then leave the changes for dispatch to commit; do not stage or commit.
- `.gitleaks.toml` and `.gitleaksignore` are added to your files for this round. M01-T07's review checks both entries.


## Round 5 (Claude writer; review REV-M01-T05 round 1 changes-required)
- Review: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-M01-T05/result-r1.md`, with evidence in `hub/.plan/work/REV-M01-T05/evidence.md`. You are a Claude writer in the same worktree and branch, so you can stage and commit. The Codex-only rules above (no `nice`, no git writes) do not apply to you.
- Required 1: three admitted fixtures are missing because hub's `.gitignore` ignores `*.sqlite`: `tests/fixtures/catalogue-floor.sqlite`, `tests/fixtures/catalogue-residue.sqlite` and `tests/fixtures/data-backup/data/hub.sqlite`. Copy them from MIR if they are absent, check each against the manifest, and stage exactly those three paths with `git add -f -- <path>`.
- Required 2: `python3 scripts/verify-name-policy.py --strict` fails with 7 errors on paths this branch adds or edits: 2 count mismatches, 4 missing digest pins for `recovery-flags-{1,2,4,7}.bin`, and 1 unlisted `legacy_names::` reference. Take the matching entries from the integration candidate's own `scripts/name-policy/allow.json` and `pins.json` in MIR, which belong to these accepted files. Add only those entries, each with its reason as MIR records it. If MIR has no matching entry for an error, stop and report it; never invent an allowance.
- Optional: remove the stale `.gitleaksignore` entries for `src/application/main/tests.rs` lines 2007 and 2013, which the literals at 1993 and 1999 replace.
- Verify on your final commit:
  - `shasum -a 256 -c LABI/admitted-M01.sha256` gives 66 of 66;
  - `python3 scripts/verify-repository-layout.py && python3 scripts/verify-provenance.py && python3 scripts/verify-name-policy.py --strict` pass;
  - `gitleaks git --redact --no-banner --log-opts=main..HEAD` reports no leaks.

  Skip cargo; the merge runs it.
- Commit with a pathspec and a conventional message whose body names the checks. The files allowed this round are the three fixtures, `scripts/name-policy/allow.json`, `scripts/name-policy/pins.json` and `.gitleaksignore`.


## Round 6 (DEC-023)
- Apply DEC-023 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md` exactly:
  - set the two mismatched entries' expected counts to 0, or remove those entries, whichever the policy file's conventions use;
  - pin the seven binary fixtures in `scripts/name-policy/pins.json` with their manifest sha256 values;
  - list the frozen `legacy_names::` reference for `src/auth/credential_recovery/tests/g24_m2_recovery.rs` in `allow.json`, with the reason "part M deprecated-alias compatibility test (DEC-023)".
- Verify on your final commit: `python3 scripts/verify-name-policy.py --strict` reports 0 errors; layout, provenance, shasum (66 of 66) and gitleaks (`main..HEAD`) still pass. Skip cargo.
- The files allowed this round are `scripts/name-policy/allow.json` and `scripts/name-policy/pins.json`.


## Round 7 (DEC-024: closure on the branch, no merge)
- Read `/Users/owner/dev/source/teslatlas-service/.plan/work/ARCH-M01-T05/analysis.md`, `evidence.md` and `closure-M01-draft.sha256`, and DEC-024 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`.
- Add the closure from MIR: the 46 files, the extra fixture, and the 2 deletions (`git rm` with pathspec, only those paths). Every added file must match the closure manifest.
- Rebase the Cargo pair: start from hub main's `Cargo.toml` and `Cargo.lock` (zip 9.4.2 stays) and apply only the parts' dependency changes. Record the two new Cargo hashes in `LABI/admitted-M01.sha256`, with a comment line citing DEC-024. If a part dependency change conflicts with hub main's versions, stop and report.
- Write the final closure manifest to `LABI/closure-M01.sha256`.
- Rerun the three policy gates (layout, provenance, strict name policy). If closure files shift name-policy counts or pins, apply entries in the DEC-023 manner, and list each one.
- Verify on your final commit, with the pinned toolchain under the lock: `shasum -a 256 -c LABI/closure-M01.sha256 && shasum -a 256 -c LABI/admitted-M01.sha256`, then `RUSTUP_TOOLCHAIN=1.98.1 cargo check --locked` and `RUSTUP_TOOLCHAIN=1.98.1 cargo test --locked --no-run`. On exit 75, wait and retry.
- Do not merge. The branch stays open for M01-T06.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M01-T05

## RESULT M01-T05
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M01-T05/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone.
