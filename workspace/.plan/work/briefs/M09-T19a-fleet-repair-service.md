# Brief M09-T19a - the Fleet repair, service part (admission, sign-in route, verbs, collector, configuration)

## Context
- Repository: the Hub. Your worktree is the working directory, on a new branch cut from `int/M09` (the take-over line with its repairs, the Mac app's take-over screens, the docs, Fleet admission, the partner library, the Fleet sign-in route, the partner verbs and main). The merges were clean as text and nothing has compiled them together: your first step is `cargo check --locked --all-targets`, fixing what the meeting broke, as its own commit.
- The full brief with the lead's rulings is `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M09-T19-fleet-repair.md`. Read it first. The repair is split in two so that it runs side by side:
  - yours: rulings 1 to 8 and 10 there, that is every finding of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-AS-M09-FLEET/findings.md` (B1 to B6, S1 to S4);
  - the other writer's (Codex, who wrote the library): ruling 9, that is every finding of `/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CL-M09-T10/findings.md`, in `src/api/fleet_api/partner.rs` and `src/auth/fleet_keys.rs` with their tests, plus the few lines in `src/application/main/dispatch.rs` that call the library's registration and key read-back (the confirmation moves into the library).
- The boundary: stay out of `partner.rs` and `fleet_keys.rs`, and do not edit the lines of the register verb that call the library. Where one of your items needs something from the library (for example the wiping of what the library holds, or a refusal code), write what you need into `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/needs-from-library.md` and build against the library's present signatures. The two branches are merged by the lead afterwards.
- One yes or no from GPT-6 Astra follows your part.

## Task, verify, constraints and done-when
- As in the full brief, for rulings 1 to 8 and 10. The contract for the Mac app goes to `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`.
- Heavy commands: `~/.agents/skills/plan/scripts/hostload.sh run --strict --wait 14400 --label M09-T19a -- ...`. Wait for the slot; a busy slot is normal. Export RUSTUP_TOOLCHAIN=1.98.1 and print `cargo --version`. Commit after every step that compiles. True merges only.
