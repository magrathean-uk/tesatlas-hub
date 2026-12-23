# Brief VEC-M01-T11 - dirty-side invalid-pair vector for CT53 (DEC-068 item 1)

## Context
- You are a dirty-side worker in a detached worktree of the Hub repository at 734fc0a, the base of `tests/fixtures/credential-pre-upgrade-vectors.json` (pre-demolition). You may read any code in it. Nothing you write reaches the clean side except the data file and the self-check record named below.
- Ruling: DEC-068 item 1 in `/Users/owner/dev/source/teslatlas-service/.plan/DECISIONS.md`; the analysis is `/Users/owner/dev/source/teslatlas-service/.plan/work/PROP-M01-T11-gaps/proposal.md`, section 1. The clean-side test that will use the vector: CT53 (`g24_m2_cli::ct053_blocked_slot_entry_and_grant`), which expects `blockedReason.ownerApi = "old_pair_invalid"` after the production OLD-D path authenticates the seeded OLD-T1 row under a candidate key and R48 classifies it as invalid.
- Find how the existing vectors file was produced (its provenance fields and any generator in the repository or in `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/`) and produce the new file the same way, through retained pre-demolition interfaces.

## Task
1. Generate `/Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/part-V2/vectors-dec068/credential-pre-upgrade-invalid-pair.json` with one Legacy case `legacy_crlf_refresh`: a synthetic 32-byte key, a synthetic access token, refresh `"\r\n"`, both ciphertexts in hex, a fresh synthetic UUID generation. Optionally a second case `legacy_space_refresh` (refresh `" "`). Top-level fields: `format` (the same format name the existing vectors use), `base` (734fc0a), `synthetic_only: true`, `vector_authority: "DEC-068"`, and per case `expected_verdict` as a name only (`empty_canonical_refresh` or `InvalidPlaintext`, whichever the base's decrypt path yields).
2. Self-check at the base, through the base's own decrypt path: each case authenticates under its key and fails to authenticate under a different key; record which verdict the base gives for the decrypted refresh.
3. Write `self-check.md` beside the file: the sha256 of the new file, the sha256 of the unchanged existing vectors file, the self-check results, and how the file was produced in one or two sentences naming interfaces only.

## Constraints
- The data file and `self-check.md` carry no code and no description of the envelope layout, key derivation or tag placement (clean-room). Keep any harness code you write inside your worktree or `$CLEAN_DEV_BUILDS`; never in the lab output folder or plan files.
- Synthetic values only: no real token, VIN, address or credential. Never print secrets beyond the synthetic test values.
- Builds: `RUSTUP_TOOLCHAIN=1.98.1`, `CARGO_BUILD_JOBS=3`, `nice -n 12`, target under `$CLEAN_DEV_BUILDS`, under the heavy-build lock via `/Users/owner/dev/source/teslatlas-service/scripts/dev/with-heavy-build-lock.sh` (on exit 75 wait and retry; the lock may be busy for an hour). No git commits, no pushes; the existing vectors file must stay byte-identical (sha256 a0d4f1e46a975603e9b4085373a53fc0fee00ec661b2de99d5444cec6299c18d).

## Done when
- Both files exist; the self-check passes for every case; the RESULT gives the new file's sha256 and the verdict name per case. If the base cannot produce an authenticated CR/LF or space refresh even through its lower-level encrypt step, stop with status blocked and say why (DEC-068 stop rule).


## Output contract
End your reply with this block, written as plain lines (no code fence), one status value picked.
The block starts with a line that is exactly: ## RESULT VEC-M01-T11

## RESULT VEC-M01-T11
status: done | partial | blocked
summary: max 5 lines
changes: files touched, or none
verification: commands run with pass or fail, or none
risks: max 3, or none
questions_for_g: design or scope questions only, or none

When the brief asks for findings, a verdict or a table, put them inside the block under `### Findings`, after the questions_for_g line; a line the brief places in the summary (such as `verdict:` and `reviewed:`) goes there instead.

Hard limits:
- The block is the last thing you write; nothing follows it. It is at most 60 lines, findings included; when the brief's Done when states a lower cap, the lower cap applies.
- Longer material goes to `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/VEC-M01-T11/` (notes.md, evidence.md) and the block references it by path. Writing there is always allowed, even under a read-only or write-only constraint. If your sandbox cannot write there, or you have no tools, cut the material to fit.
- status says whether you finished the task, not what you found: a review or validation that completed is done, whatever its verdict.
- No time estimates or dates. UK English, hyphens not em-dashes, no emojis.
- Touch only files the brief names. Never push, never merge, never switch branches. Commit only when the brief says so.
- Write each RESULT key exactly once and add no other keys; fold round notes into that one line. A partial or blocked status names its cause in the summary.
- Run the verify command on your final commit, after any rebase, never on an intermediate one.
- If a verify command needs something that exists in the main checkout (/Users/owner/dev/source/teslatlas-service/hub) but not in your worktree, such as `.venv`, link it in (`ln -s /Users/owner/dev/source/teslatlas-service/hub/.venv .venv`, git-ignored); never install into it.
- Do not run `clean-development doctor` or repair storage tooling; G leaves clean-development issues alone. Exception: a brief may authorise the read-only `clean-development doctor` explicitly; then run it for diagnosis only and never repair.
