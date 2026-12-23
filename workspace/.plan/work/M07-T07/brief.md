# Brief M07-T07 - run journey 6 on a lab Hub (H2; M07-T07; night window)

## Context
- Placement: the workspace checkout, in place. Hub: `/Users/owner/dev/source/teslatlas-service/hub` at its `main` head (record the sha; at least `eefa1b1`, which has every merged M07 change). Never change its HEAD, index or branch.
- Criteria: the block "### M07-T07" and the M07 Definition of Done item "H2 journey 6" in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M07-clients.md`. The contract served must be exactly the H1 contract `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T06/contract.md`.
- Binary: reuse the release binary M03-T02 builds tonight, if its sha matches the recorded hub sha (see `.plan/work/M03-T02/receipt.md`). Otherwise build once with `RUSTUP_TOOLCHAIN=1.98.1 /Users/owner/dev/source/teslatlas-service/scripts/dev/run.sh hub cargo build --release --locked` under `/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh` (on exit 75, wait 5 minutes and retry).
- Clients: the Node reference client in `hub/sdk-typescript`, run with npm 12.1.0 from a scratch prefix (DEC-037: install `npm@12.1.0` with `npm install --prefix $TMPDIR/npm1210` outside the project and put a wrapper first on PATH); Home Assistant at `/Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant` (`e022199`), via its test harness or a loopback run.
- Night window only, one heavy job at a time. No Tesla traffic, no live TeslaMate, loopback only.

## Task
1. Start a lab Hub on loopback, with a fresh store under `~/dev/machine/records/teslatlas/hub-evidence/M07-T07/store` (internal, mode 0700). Give it data for two cars with different grants: synthetic data from the hub's own fixtures, or the M03-T02 rehearsal store plus a synthetic second car. Record which.
2. Pair the Node client with a grant for car A and Home Assistant with a grant for car B. Then:
   - sync both;
   - rotate one token, using the grace rules of the contract;
   - revoke one device while the other keeps working across current, history, packs and cursors;
   - prove that a cross-car digest request returns 404.
3. Record each step's request and outcome as the raw evidence, in the internal evidence directory: status codes, profile ids and hashes, with no tokens printed.
4. Stop the Hub. Delete nothing.
5. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T07/receipt.md`, a redacted attestation: the hub sha and binary sha256, the data source, every step with pass or fail, and the sha256 and path of each raw file. No tokens, VINs or coordinates.

## Constraints
- Write only `~/dev/machine/records/teslatlas/hub-evidence/M07-T07/**` and `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T07/`. No git writes, no network beyond loopback. Never print secrets.

## Done when
- The M07-T07 verify passes: `test -s .plan/work/M07-T07/receipt.md`, the evidence directory exists, and hub-evidence is mode 700.

## Coordinator amendment (DEC-050)
- The night-window clause no longer applies: run now. Other jobs may be running. Build the release binary yourself (M03-T02 has not run yet), with `CARGO_BUILD_JOBS=6`, under the heavy-build lock with retry on exit 75. Record its sha256 in the receipt so M03-T02 can reuse it at the same hub sha.
- Hub main is now `fadcafc` (pushed). It includes every M07 change.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M07-T07

## RESULT M07-T07
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M07-T07/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
