# Brief EGRESS-RESPONSE-END - a Fleet response that completes after the window's end is dropped

<task>
Hub worktree from integ/20261121d (a57b78d5: main 6e81ab76 plus STREAM-PACE, WINDOW-DRIVE-GRACE and M03-T27a; it lands on main after tonight's suite). Defect (REV-CX-WDG-B, the P1 at `src/api/fleet_api/egress.rs:169`; the same at the signed end on main): a Fleet response in flight at a window end (signed, or the grace end) is cut only by the timer and the 1 s recheck, and the window is not rechecked when the response completes, so a body that completes after the end can be accepted. One outcome: when a response completes, egress rechecks the window, and a body that completes after the window's end is dropped with the window-end refusal and never stored.
</task>

<context>
Findings: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WDG-B/findings.md (the egress finding) and /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WDG-B/findings.md. The window gate's interface: `src/collection/window/gate.rs` (read only).
</context>

<scope>
Files: `src/api/fleet_api/egress.rs` and its tests (the existing test module beside it, or a new test file), `provenance-manifest.json` if a file is new. Not `gate.rs`, `controller.rs` or `supervisor.rs` (another task owns them next). No Tesla traffic: tests use the existing doubles. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/EGRESS-RESPONSE-END-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `egress_window_end_` (more than zero tests): a response that completes before the end is delivered; one that completes after the signed end is dropped with the window-end refusal; the same against a grace end; a body still streaming at the end is dropped, not truncated and stored; requests outside a window behave as before. Still passing: `fleet` and the drive-grace and window-gate filters the integration carries (name the ones you ran). `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/EGRESS-RESPONSE-END/notes.md: where the recheck sits, the refusal used, the tests. End with the RESULT block, at most 8 lines.
</output>
