# Brief REV2-AS-M09-FLEET - yes or no on the service part of the Fleet repair

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Frozen commit `e003bfaf` (branch `task/M09-T19a-fleet-repair-service`, before the lead merged other branches into it). This round covers the repair only: `git diff 55e7a814..e003bfaf` (two commits, 26 files). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- Your review of c204f696: `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-FLEET/findings.md` (B1 to B6, S1 to S4, notes). What the repair was told to do, with the lead's rulings: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T19-fleet-repair.md` (rulings 1 to 8 and 10) and `M09-T19a-fleet-repair-service.md` beside it. The writer's result, the new contract for the Mac app and its notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/result.md`, `interface.md`, `needs-from-library.md`. Claims to be checked, not trusted.
- Not in this round: the partner library (`src/api/fleet_api/partner.rs`, `src/auth/fleet_keys.rs`); its repair has its own approving yes-or-no from another reviewer.
- Reported executing results at e003bfaf: `cargo check --locked --all-targets`; Clippy with -D warnings; `--test cli_admission` 15 of 15; 916 library tests in the Fleet, sign-in, vault, launch-agent, operator and collector areas with one test that fails only under suite load; the repository gates.

## Task
1. For each of B1 to B6 and S1 to S4: fixed or not at e003bfaf, with path:line.
2. Look hardest at:
   - B1: is every vehicle action refused before any send at the command line and at both places where a running service would execute it (Legacy and Fleet), for every mapped action and for wake; is there any other reachable caller of the send functions; does the test drive a running service in an open window and assert that nothing was sent;
   - B2: can a configuration that carries telemetry or command-proxy sections still lead to a send, at admission, at start, or through the maintenance loop;
   - B3: the three waiting states and the two new verbs (`setup-fleet discover`, `setup-fleet activate`): can any of them let the Hub serve in a state it should refuse, send anything before the owner acts, or leave the owner in a new dead end; the writer notes that discover does not refresh the stored access token, so a late retry needs a new sign-in: is that a dead end or an honest refusal with a way out;
   - S4 and ruling 4: a successful redeem no longer switches collection on, and nothing but the activation step does;
   - S1, S2 and ruling 5: the sixth key (the binding), abandoned attempts, failures before a send, and the replay record per issuer, application and slot;
   - B6: the scope check before the replacing commit, and that the old login survives a refused grant;
   - B4, S3: the protected output paths (also through a linked parent) and the temporary file;
   - B5: wiping from the moment of decoding, part-way failures, and the pre-sized buffers; the writer notes that the JSON parser's scratch space for escaped strings is not wiped: say how far that reaches.
3. Name a new defect only where the repair itself introduces one.
4. Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV2-AS-M09-FLEET/findings.md`.

Blocking means: a secret or token can leak, be lost or be used outside its rules; anything reaches Tesla outside a window; a vehicle command can be sent; the user is left without a working login; or the offered Fleet path cannot be completed in production. Anything else is a note, five at most.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`). Do not open TeslaMate's source code.
- This is the one yes or no for the service part of the Fleet repair. It is not a fresh review.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: e003bfaf`.
