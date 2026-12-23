# Brief ASTRA-B2-P10 - a second reading of the Astra review's part 10: Packs: building them, admitting them and proving where they came from

## Context
- The Tesatlas Hub (`/Users/owner/dev/source/teslatlas-service/hub`, public repository `magrathean-uk/tesatlas-hub`) was reviewed in parts by GPT-6 Astra chats in Codex cloud, on Linux, at commit `0746980d`. Part 10 is finished. You are the reader from the other vendor: you decide, for the lead, what of this part lands. You work read-only.
- The part's own report is its comment on the plan issue: `gh api repos/magrathean-uk/tesatlas-hub/issues/9/comments --paginate --jq '.[] | select(.body | startswith("## Part 10:")) | .body'`.
- Its pull requests: `gh pr list --repo magrathean-uk/tesatlas-hub --state open --label astra-part-10 --json number,title,labels,body`. Each is two or more commits on `0746980d`: a failing test alone, then the fix. Their heads are already fetched as `refs/remotes/pr/<number>` in the Hub repository: read with `git log 0746980d..refs/remotes/pr/<n>`, `git show`, `git diff 0746980d...refs/remotes/pr/<n>`. Its issues: `gh issue list --repo magrathean-uk/tesatlas-hub --state open --label astra-part-10 --json number,title,labels,body`. Reviews that bots left on each pull request (Copilot and Sentry's Seer): `gh api repos/magrathean-uk/tesatlas-hub/pulls/<n>/reviews` and `gh api repos/magrathean-uk/tesatlas-hub/pulls/<n>/comments`: read them as a third opinion, not as truth.
- Main has moved a little since `0746980d`. Your working directory is main at `bc911e27`: it adds test-only commits (two boundary tests, one test fixture moved, the journal test on the private test volume). Landing within a day, and merged with main already on its branch `task/M09-T12-fleet-app`: the Fleet sign-in route (`src/collection/collector/fleet_*.rs`, `src/api/fleet_api.rs`, `src/runtime/fleet_figures.rs`, the `setup-fleet` verbs in `src/application/main/dispatch.rs` and `control.rs`, `src/auth/credential_sign_in/exchange.rs`, `src/platform/start_preflight.rs`, `src/platform/macos_launch_agent.rs`, `src/runtime/diagnostics.rs`, the scheduler's Fleet cadence bound in `src/collection/collector/scheduler.rs` and `src/runtime/config.rs`, and the Mac app's Fleet screens). Say for every pull request whether it touches one of these files and how hard the collision is (`git diff 0746980d...refs/remotes/pr/<n> --stat` against `git diff bc911e27...task/M09-T12-fleet-app --stat`). The first batch of this review (20 pull requests) is on main since `00c05d06`; three of its pull requests are held (#19, #39, #44) and are not yours.
- The owner's team has accepted a design for storage and publication cost (`/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T20/design.md`) and has these tasks open: a census and reclamation of pack files, the import state compacted, a backup scratch budget, two byte-integrity debts (the updates-only "unchanged" by logical content; a digest check on legacy pack bytes that are sent), start phases measured. A pull request or issue of this part that overlaps one of them is judged against that design, and you say so.
- Rules the lead already gave the chats: `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/replies-given.md`. The owner's decisions that are not to be reopened are listed in each pull request's prompt context: collection only inside signed windows of at most four hours; no vehicle commands; a migration takes over the source login; Fleet is polling only.
- The chats ran on Linux only. Nothing macOS-specific was built or run by them, and nothing was run against real data.

## Task
For every pull request of this part:
1. Is the defect real at `0746980d`, and is it still present on main at `bc911e27`?
2. Does the test fail for the reason claimed, read as code (the lead runs each proof on the Mac afterwards)? Give the proof for the lead's tool in one line: the test commit, the fix commit, and the spec or specs (`lib=<filter>`, `bin=<filter>`, `test=<target>[:<filter>]` or `appkit=<TestClass>`).
3. Is the fix correct and the smallest correct change? What does it change that a user, the Mac app or the phone can see? What does it cost at run time (for example a stronger flush on every commit, an extra read on every request)?
4. What must be checked on a Mac before it lands, because Linux could not show it?
5. Does it collide with what landed or is landing (the files named above, and the other pull requests of this batch listed in `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/prs.tsv`)? Say which and how hard.
Then one verdict per pull request: `land` (as it is), `land-with-change` (name the change exactly), `hold` (name what must be measured or decided first) or `decline` (why).

For every open issue of this part: is the defect real, is the severity right, what would a fix touch, and one of: fix before the Hub is installed on the owner's Mac, fix before 1.0, backlog, or not a defect.

For every question the part left "for the owner": is it a product decision that only the owner can take (privacy, scope, wording shown to users), or a rule the lead can set? Draft the answer in two sentences with your recommendation.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b2/part-10.md`: first a table with one row per pull request (number, severity, verdict, one-line reason), then one short section per pull request with points 1 to 5, then the issues, then the questions. End the file with a block the lead's script can read, exactly in this form, one line per pull request that is `land` or `land-with-change`:

```
PROOFS
<pr number> <test commit sha> <fix commit sha> <spec> [<spec> ...]
```

## Constraints
- Read-only except that one file. No builds, no tests, no git writes, no comment, label, review or any other write on GitHub. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code. Do not start any service. UK English, no em dashes, no time estimates.
- Be exact and brief: path:line for every claim about code; no style points; at most 250 lines.

## Done when
- The file exists with a verdict for every pull request, a disposition for every issue, a draft for every question and the PROOFS block; the RESULT repeats the table.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT ASTRA-B2-P10

## RESULT ASTRA-B2-P10
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ASTRA-B2-P10/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/ASTRA-B2-P10/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label ASTRA-B2-P10 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
