# Brief REV-AS-M09-FLEET - the one review of the Fleet lane written by Claude: admission, the sign-in route and the partner verbs

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Frozen commit `c204f696` (branch `task/M09-T18-fleet-partner-verbs`). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. What to review:
  - Fleet admission (M09-T08): `git diff b742dbc6..fa906549`;
  - the Fleet sign-in route (M09-T09) and the partner verbs (M09-T18): `git diff f17d9600..c204f696`. In that range the merge `c6578eca` only brings in two commits you have already judged or that the lead has accepted (`4d1015c6`, `b346e40a`, the take-over follow-up): skip their content. Three `chore(merge)` commits fix where branches met: read them.
- Not in this review: the partner registration and key library itself (M09-T10, `src/api/fleet_api/partner.rs` and its key storage as of `c7e00e1d`). GPT-6.1 wrote it, so another reviewer has it. Judge here how it is called, not how it is built.
- The owner's decision: a new user who does not migrate is offered Fleet or Legacy, each with a sign-in. Fleet means polling only, with the user's own Tesla developer application: no vehicle commands, no telemetry push, no public endpoint on the Hub. The user hosts the Hub's public key on a domain of their own, and Tesla requires that domain to be registered.
- Design: `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-TOKEN-ONBOARDING/design.md` (tasks T-B1 to T-B3) with `survey-fleet.md` beside it. Acceptance: the blocks M09-T08, M09-T09 and M09-T18 in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`. The writers' results and the contract for the Mac app: `.plan/work/M09-T08/result.md`, `.plan/work/M09-T09/result.md` and `notes.md`, `.plan/work/M09-T18/result.md` and `notes.md`, under `/Users/owner/dev/source/teslatlas-service/`. Claims to be checked, not trusted.
- The Hub's standing rules: Tesla is contacted only inside signed collection windows, through the egress gate, asked immediately before each send; logins live in the vault with an origin and a refresh owner; secrets never appear in arguments, the environment, logs, reports, crash text or files outside the vault.
- Executing results as reported at c204f696: the `fleet_admission_*`, `fleet_sign_in_*` and `fleet_partner_*` library tests, `--test cli_admission`, Clippy with -D warnings and the repository gates pass. Nothing has run against Tesla or against a running service.

## Task
Review for correctness and for the safety of the secrets. Walk each of these through the code and say what you found:
1. Admission: only the Hub's own Fleet grant (origin `fleet_oauth`, the Hub as refresher) is admitted; a supplied Fleet write is refused; rows stored before the un-park are blocked at load and at refresh; the lazy barrier cannot be bypassed or recorded by anything but the Hub's own grant; Fleet needs an open window and stops at its deadline.
2. Sign-in, begin: needs an open window; what the binding is, how long it lives, whether it is single-use; the authorise address (region, scopes, redirect address, state).
3. Sign-in, redeem: exactly the five keys; a token-named key refused before any value is read; the exchange gated by the window; what ties the redeem to its begin when the input carries no state (replay of a code, a redeem without a begin, a begin from another region or client); the client secret's whole life and its wiping, on success and on every failure; what is stored and under which origin; the car discovery afterwards, inside the same window.
4. The partner verbs: the public-key export (when the key pair is made, what is written and where, an existing file or a link at the output path, that nothing private can be written out); the registration (exactly four keys, the window gate before each send, the partner token's life, the already-registered case, the read-back of the key Tesla holds and the two refusals, the handling of the domain text).
5. Reachability in production: can a new user who chooses Fleet get from a fresh install to a collecting Hub (start, open window, begin, redeem, discovery, collector) without a state the service refuses to start in or two steps that wait on each other? Say exactly where it stops if it does.
6. What must still be refused: any vehicle command on a Fleet Hub, the telemetry configuration, a Fleet request outside a window, a Legacy and a Fleet login interfering with each other's slot.
7. Secrets: the client secret, the partner token and the tokens in every output, error, log line and file this code touches.

Report blocking defects, then at most eight should-fix items, then at most five notes. Blocking means: a secret or token can leak, be lost or be used outside its rules; anything reaches Tesla outside a window; a vehicle command can be sent; the user is left without a working login; or the offered Fleet path cannot be completed in production. Every item needs path:line at the frozen commit and the concrete sequence (state before, event, wrong outcome). No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-FLEET/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one review of these three tasks: list every defect class now. One repair follows, then one yes or no.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: c204f696`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-AS-M09-FLEET

## RESULT REV-AS-M09-FLEET
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 80 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-FLEET/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-FLEET/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-AS-M09-FLEET -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
