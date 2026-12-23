# M09-T24 - the other `setup-fleet` verbs print their refusals in the contracted form

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first (lane label M09-T24; all eleven rules). Your branch is new, cut from `task/M09-T12-fleet-app` at 7cdf8930 (the Fleet line with the figures repair M09-T21 and main 2032c019 merged in). The acceptance is the block `### M09-T24` in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`.

What is known. The contract (sections 1 and 11 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`) says a refusal is the bare line `<code>: <text>` on standard error, and the app's `HubFleetRefusal.parse` reads that form. The `figures` verb already prints it (M09-T21, see how its repair did it in `src/application/main/` and `tests/cli_admission.rs`). Every other `setup-fleet` verb prints the binary's name first (`tesatlas-hub: <code>: <text>`), so with the real service the app cannot read the code and shows raw text. The app's tests use a fake runner and never saw it.

The task.
1. Every `setup-fleet` verb prints the contracted line on refusal. Follow the convention the figures repair chose; one shared path for all the Fleet verbs, not a copy per verb. Other commands of the binary keep their present form: change only the Fleet verbs.
2. A command-line test asserts the whole standard error line for each refusal code of each verb (whole lines, not `contains`).
3. The same test writes the lines the built binary really prints to a fixture file in the app's test resources, and one test in the app's Fleet refusal tests parses every line of that fixture with `HubFleetRefusal.parse` and gets the code back. If writing a fixture from a Rust test is the wrong shape here, say why in your notes and choose a checked-in fixture plus a Rust test that fails when the binary's output differs from it.

Limits: the files named in the acceptance block, the app's Fleet refusal tests and the new fixture. No change to what a refusal means, to its codes or texts, or to any other command's output. Exit codes stay as they are.

App tests need the owner at the Mac: the lane refuses them when he has been away for ten minutes (exit 75 with a text). Then finish what you can and report the app tests as NOT RUN: owner away; never retry in a loop and never stop a test host that is running.

Verify in one lane entry: `cargo check --locked --all-targets`, `cargo test --locked --test cli_admission`, Clippy with `-D warnings` on the changed crate, the four gates, then `TESATLAS_HUB_SNAPSHOT_RESULT_BUNDLE=<job folder>/tests.xcresult nice -n 12 scripts/test-macos-appkit-focused.sh <every class whose name contains Fleet>`. Report the counts.

Stop rule: if a verb's refusal is printed from a place shared with non-Fleet commands and cannot be changed for Fleet alone without touching them, stop and report the choice instead of changing other commands.

Notes go to `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T24/notes.md`.
