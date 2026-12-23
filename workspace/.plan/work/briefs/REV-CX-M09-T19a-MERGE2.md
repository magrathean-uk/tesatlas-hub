# Brief REV-CX-M09-T19a-MERGE2 - yes or no on the Fleet line's second merge of main

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`, frozen commit `37ee797a` (branch `task/M09-T19a-fleet-repair-service`): the merge `437f44d6` (parents `7c5688bc`, the Fleet line, and `0746980d`, main) and two test commits after it, `8f665dac` and `37ee797a`. Read with `git show`, `git diff` and `git grep` (for the resolution: `git show 437f44d6` with its combined diff, and `git diff 7c5688bc 437f44d6`, `git diff 0746980d 437f44d6`); do not check out or switch branches.
- You approved this line's first merge of main (`/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T19c/findings.md`). The lead's brief for this one: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/merge-main-2-brief.md`; the writer's record, file by file: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/merge-main-2.md`; its result: `result.md` in the same folder. The Fleet line's contract: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`.
- The writer states: four conflicts resolved (`dispatch.rs`, `exchange.rs`, `macos_launch_agent/tests.rs`, `diagnostics.rs`); main's Start `preflight` is the library's and reads only bounded data, with the Fleet waiting states as a third macOS rule; every token request body is owned by its request and wiped on release, the Fleet refresh included (`FleetAuthApi::refresh` in `src/api/fleet_api.rs` changed from an unwiped copy to the wiping owner; the owner path in `exchange.rs` no longer uses `mem::take`); tests moved into two new files because of the 3000-line limit; four assertions changed and two tests no longer exist, each with its reason in the record.
- Reported executing results at 37ee797a, umask 022: `cargo check --locked --all-targets`; 528 named library tests; the binary's tests 176; Clippy with -D warnings; the Linux compile check; the four gates. One test (`fleet_keys_refuses_wide_permissions_and_busy_writer`) failed once on a lock race and passed on every rerun.

## Task
Answer yes or no: is this merge a correct union of both sides? Check in particular:
1. Token request bodies: on every path that sends a token request (owner sign-in exchange, refresh, the Fleet code exchange, the Fleet refresh, the redeem, the partner token), is the body owned by its request and wiped when the last reference drops, as main's pull request made it? Is the change in `src/api/fleet_api.rs` complete and is nothing copied into an unwiped buffer on the way (logging, retries, error paths)?
2. `preflight` and the production start: do main's bounded-read rules still hold with the Fleet waiting states added (no whole-store check, no pack opened, the zero-read assertions still binding)? Does the code compile for Linux with the Fleet verbs (no macOS-only item named from shared code)?
3. `diagnostics.rs` and `status`: free of place names, addresses and coordinates, the Fleet lines included.
4. The changed assertions and the two tests that no longer exist (the record's risk list): is each change forced by a rule of one side that the other side's test contradicted, and is the kept rule the right one (main's codes and words for shared rules, the Fleet contract for Fleet rows)? Name any assertion that was weakened without need.
5. The moved tests: moved whole, none lost (compare the test names of `7c5688bc` and `0746980d` with `37ee797a`).
6. Anything of main's 20 review fixes, of the dependency update or of the Linux fix that the resolution dropped or bypassed on a Fleet path (path admission before a store open, the listener policy on the Fleet ingress, the client claim check).

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T19a-MERGE2/findings.md`.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- This is the one yes or no for this merge.

## Done when
- The summary starts with `verdict: approve` or `verdict: changes-required`, then `reviewed: 37ee797a`.
