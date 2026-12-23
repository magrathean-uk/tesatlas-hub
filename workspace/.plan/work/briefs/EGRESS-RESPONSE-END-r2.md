# Brief EGRESS-RESPONSE-END round 2 - repair after the Codex review

<task>
Same worktree and branch as round 1 (task/EGRESS-RESPONSE-END-egr, head ef5cf5cc). The Tier A review asks for changes: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-EGRESS/findings.md (read it whole). Lead ruling, three items, each with a test that fails on ef5cf5cc and passes after:
1. P1 (egress.rs:63-80, 188-196, 215-220): the completion check compares against the deadline the gate itself established for the permit (its own reading and budget), never against a deadline rebuilt from a wall reading egress took before the gate's reading. A wall step back between the two readings cannot move the check past the signed or grace end.
2. P2 (egress.rs:188-196): a send whose outcome proves the request was not sent (`RequestNotSent`) keeps that outcome; the completion check replaces only a response that was sent and completed after the deadline. The refresh job can then close its started receipt and release its input fence as on the baseline.
3. Credential exchanges (`TokenExchange` permits: Fleet refresh, Fleet code redemption, and the Legacy exchanges that share `bound`): the completion check does not discard a complete exchange response, because Tesla may have rotated the refresh token in it; the exchange keeps its existing allowance and timer cut exactly as on main. Ordinary request permits (Fleet and Legacy data reads, partner calls) keep the new completion check.
</task>

<scope>
Files: `src/api/fleet_api/egress.rs` and `src/api/fleet_api/tests.rs`; a test beside `src/auth/fleet_credentials.rs` only if item 2's receipt release cannot be shown from the egress tests (then name it in your notes). Not `gate.rs`, `controller.rs` or `supervisor.rs`. If a fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/EGRESS-RESPONSE-END-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Three new tests under `egress_window_end_` for the three items; the round-1 tests still pass; `fleet`, `fleet_credentials`, `credential_sign_in`, `legacy` and the drive-grace and window-gate filters pass (name the ones you ran). `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/EGRESS-RESPONSE-END/notes.md: each item in one line with its test. End with the RESULT block, at most 8 lines.
</output>
