# Brief REV-CL-M09-T10 - the one review of the Fleet partner registration and key library

## Context
- Repository: the Hub. Your working directory is a detached checkout at the frozen commit `c7e00e1d` (branch `task/M09-T10-fleet-partner`). Review `git diff b742dbc6..c7e00e1d` (two commits, four files, about a thousand lines: `src/api/fleet_api/partner.rs` and what it needs for key storage). Read-only: do not edit, build or test.
- You are the independent reviewer: GPT-6.1 (Codex) wrote this library. Do not take its result on trust: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T10/result.md` and the evidence beside it.
- What it is for: Fleet polling with the user's own Tesla developer application. The Hub makes a P-256 key pair, the user hosts the public key on a domain of their own at `/.well-known/appspecific/com.tesla.3p.public-key.pem`, and the Hub registers that domain with Tesla in the user's region using a partner token from the client-credentials grant. No vehicle command is ever sent and the Hub has no public endpoint. Design: task T-B3 in `/Users/owner/dev/source/teslatlas-service/.plan/work/PLAN-TOKEN-ONBOARDING/design.md` with `survey-fleet.md` beside it. Acceptance: the block M09-T10 in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`.
- How it is called is on another branch and with another reviewer; judge the library and its own tests here.
- The Hub's standing rules: Tesla is contacted only inside signed collection windows, through the egress gate, asked immediately before each send; secrets never appear in arguments, the environment, logs, reports, crash text or files outside the secrets directory; the secrets directory is private and stays out of backups.
- Reported executing results at c7e00e1d: 18 library tests pass, Clippy with -D warnings passes. Nothing ran against Tesla.

## Task
Review for correctness and for the safety of the secrets:
1. The key pair: how it is generated, where the private key is written, with which permissions and in what order relative to making the directory private (the second commit changes that order: is the fix complete?), what happens when a key already exists, when the file is damaged, and on a crash between steps; that the private key cannot be exported, logged or included in a backup.
2. The public key as exported: the encoding is what Tesla's Fleet documentation asks for (a PEM public key on the prime256v1 curve); the same key every time.
3. The partner token: the request (grant, audience, scopes, region), the client secret's whole life and its wiping on success and on every failure, the token's life, and that neither can reach an error, a log line or a diagnostic.
4. The registration: the request, which answers count as success, which as already registered, which as a refusal; the stable error codes; retries, if any, and whether they are gated; the handling of the domain text (what is accepted, what is sent, anything that could turn a domain into a different host or path).
5. The window gate: asked immediately before each send, with no path that sends without it; nothing is sent when the window closes between two sends.
6. The tests: do they prove what they claim, or do they assert against the library's own doubles in a way that would pass with the fault present.

Report blocking defects, then at most eight should-fix items, then at most five notes. Blocking means: a secret or token can leak, be lost or be used outside its rules; anything reaches Tesla outside a window; the private key can leave the secrets directory or enter a backup; or registration can report success when the domain is not registered. Every item needs path:line at the frozen commit and the concrete sequence (state before, event, wrong outcome). No style points.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M09-T10/findings.md`.

## Constraints
- Read-only except that folder. No builds, no tests, no git writes, no network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one review of this library: list every defect class now. One repair follows, then one yes or no.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: c7e00e1d`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV-CL-M09-T10

## RESULT REV-CL-M09-T10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-CL-M09-T10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV-CL-M09-T10/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV-CL-M09-T10 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
