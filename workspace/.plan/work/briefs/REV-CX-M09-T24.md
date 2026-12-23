# Brief REV-CX-M09-T24 - review of the contracted refusal lines for the `setup-fleet` verbs

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. The change is one commit, `fc05e624` on branch `task/M09-T24-fleet-refusal-lines` (parent 7cdf8930, the Fleet line). Files: `src/application/main/control.rs`, `tests/cli_admission.rs`, `macos/TesatlasHubApp/TesatlasHubAppTests/FleetSignInFlowTests.swift`, the new fixture `macos/TesatlasHubApp/TesatlasHubAppTests/Fixtures/fleet-refusal-lines.json`, `provenance-manifest.json`. Read with `git show`, `git diff` and `git grep`; do not check out or switch branches.
- What it is for. The contract (sections 1 and 11 of `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T19a/interface.md`) says a `setup-fleet` refusal is the bare line `<code>: <text>` on standard error, and the Mac app's `HubFleetRefusal.parse` reads that form. Before this change every verb but `figures` printed the binary's name first, so the app showed raw text. The acceptance: block `### M09-T24` in `/Users/owner/dev/source/teslatlas-service/.plan/milestones/M09-takeover-onboarding.md`. The writer's result and notes: `/Users/owner/dev/source/teslatlas-service/.plan/work/M09-T24/result.md`, `notes.md`.
- The writer states: all Fleet verbs except `figures` go through one report path; other commands keep `report_outcome`; no exit code changed; the command-line test checks 29 cases over 11 codes as whole lines and writes the fixture the app test parses; some sign-in refusals print their code twice because `setup_refusal` in `dispatch.rs` is shared with Legacy `setup` (left as it is).

## Task
Report every defect class once, with file and line and a concrete failure (state, event, wrong outcome). In particular:
1. Coverage: is there any `setup-fleet` verb or refusal path (including errors raised before the verb's own code runs, such as argument parsing, configuration loading or a store that cannot open) that still prints a line the app cannot parse?
2. Scope: did any non-Fleet command's output, or any exit code, change?
3. Success paths: does any Fleet verb's success output or standard output change?
4. The fixture loop: can the Rust test pass while the fixture and the binary disagree, or can it write the fixture in a way that leaves the tree dirty in a normal `cargo test` run on a clean checkout?
5. The doubled code: does the app read the right code for those lines, and does anything else (logs, the app's shown text) now show the code twice?

## Output
`/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-M09-T24/findings.md`: verdict `approve` or `changes required`, then the findings. Correctness only, no style.
