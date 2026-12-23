# M09-T24 final - two test fixes the lead rules after Codex's second answer

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M09-T24). Continue on `task/M09-T24-fleet-refusal-lines` (bc027bf5). Codex's second answer: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-CX-M09-T24/findings.md`. Make exactly these two changes, test files only:

1. `tests/cli_admission.rs` (about line 1563): restore drift detection. After all line assertions pass, compare the generated document with the checked-in fixture. If they differ, write the new document (so a deliberate update can be committed) and then fail with a message that names the fixture and says to commit it. An unchanged fixture passes and writes nothing.
2. `src/application/main/fleet_cli_tests.rs` (vault list, about lines 53-55): add every code `CredentialStoreError::code` defines in `src/auth/credential_vault.rs` that the list lacks, at least `credential_store_unavailable`, `durability_unavailable` and `secrets_backup_exclusion_failed`. Read the codes from that function; name in your notes any you added.

Verify in one lane entry: `cargo test --locked --test cli_admission`, the unit test `every_fleet_refusal_code_is_reported_as_its_bare_contract_line`, Clippy `-D warnings`, the four gates. No app tests needed (no app file changes). Commit with pathspecs; update `notes.md`.


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT M09-T24

## RESULT M09-T24
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. If you wrote anything after it, write the whole block again as your final message. It is at most 150 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T24/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- From your first commit or first finding on, keep `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/M09-T24/progress.md` current: three to eight plain lines (done so far, what is left, the next step), no RESULT keys. If the run stops at a turn or time limit, those lines are what the orchestrator sees. Skip it when you cannot write there.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- Write repository-relative paths in the block (for example src/a.py, never the absolute path of the checkout or your worktree).
- A command that is a full suite, a release build, a simulator, VM or lab run, or that you expect to run over about five minutes, goes through `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 120 --label M09-T24 -- <command>` (a compound command via `/bin/bash -c '...'`). When it prints `deferred` or exits 75 (no slot within 120 s, or an unusable lock directory), report status partial with `verify deferred: heavy slot busy` in the summary and never run that command without the slot.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not repair storage tooling; G leaves clean-development issues alone. For diagnosis run the read-only `clean-development report`.
