# Brief REV2-CL-M09-T19b - yes or no on the repaired Fleet partner library

## Context
- Repository: the Hub. Your working directory is a detached checkout at the frozen commit `4734dfa1` (branch `task/M09-T19b-fleet-repair-library`). This round covers the repair only: `git diff 55e7a814..4734dfa1` (one commit: `src/api/fleet_api/partner.rs`, `src/auth/fleet_keys.rs`, and ten lines in `src/auth/fleet_credentials.rs`). Read-only: do not edit, build or test.
- You are the independent reviewer of this part: GPT-6.1 (Codex) wrote the library and its repair. The review it answers was written by an earlier Claude reviewer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M09-T10/findings.md` (B1, B2, S1 to S8, five notes).
- What the repair was told to do: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T19b-fleet-repair-library.md` and its second run's `M09-T19b-fleet-repair-library-r2.md` beside it. The writer's records: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19b/notes.md` (path:line per item), `interface.md`, `evidence.md`. Claims to be checked, not trusted.
- Another writer is repairing the rest of the Fleet service on a sibling branch; how the library is called is judged there. The lines in `fleet_credentials.rs` are in scope only as the mapping of the library's new refusals.
- Reported executing results at 4734dfa1: `cargo check --locked --all-targets`; library tests fleet_partner 22 of 22 and fleet_keys 12 of 12; `--test cli_admission` 15 of 15; Clippy with -D warnings; layout, strict naming and provenance gates; the commit hook's secrets scan passes.

## Task
1. For each of B1, B2 and S1 to S8: fixed or not at 4734dfa1, with path:line.
2. Look hardest at:
   - B1: the Time Machine exclusion really precedes the first byte of the private key on every path, including a fresh data directory, and a refusing exclusion writes no key and exports nothing;
   - B2, S1, S3: success is reported only after the key Tesla holds for the domain has been read back and equals the Hub's; every answer shape the code does not know becomes a plain failure by status class; no path is left that reports "already registered" or "registered" without that read-back;
   - S2: the staged write, the barriers and the rename; what a crash leaves at each point; how an empty, torn or foreign key file from an earlier build is handled, and that the reuse path cannot export a key that is not durable;
   - S5: the permit kind for the token request and for each later send;
   - S7: the wiping of the form, the request body, the bearer header, the response body and the key's encodings, on success and on every failure, and whether the full-size allocation claim holds;
   - the PEM written to disk: its bytes are unchanged by the reshaping of the marker lines (the hook fix), and a test pins them;
   - S6: the new tests can fail for the fault they are named for.
3. Name a new defect only where the repair itself introduces one.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CL-M09-T19b/findings.md`.

Blocking means: a secret or token can leak, be lost or be used outside its rules; anything reaches Tesla outside a window; the private key can leave the secrets directory or enter a backup; or registration can report success when the domain is not registered with the Hub's key. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, no tests, no git writes, no network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one yes or no for the library. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 4734dfa1`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT REV2-CL-M09-T19b

## RESULT REV2-CL-M09-T19b
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV2-CL-M09-T19b/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REV2-CL-M09-T19b/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label REV2-CL-M09-T19b -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
