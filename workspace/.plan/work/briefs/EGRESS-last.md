# Brief EGRESS-last - token exchanges keep their baseline deadline

<task>
Same worktree and branch (task/EGRESS-RESPONSE-END-egr, head 18a4d0cb). The last Codex re-check (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-EGRESS/findings.md) closes P2 and confirms that exchanges keep a complete response, but finds a new P2: the post-gate wall sample of round 2 can cut an in-flight refresh inside its existing allowance after a large backward clock step (egress.rs:176-191, 242-245). Lead ruling at the review cap (no third review; the tests prove it): one bounded fix. `TokenExchange` permits compute their wall deadline exactly as on the base a57b78d5 (no post-gate sample); ordinary request permits keep round 2's earlier-of-two readings. The remaining P1 edge (a backward then forward step inside one gate call) is accepted and moves to the backlog, where the gate will expose its own deadline.
</task>

<scope>
Files: `src/api/fleet_api/egress.rs` and `src/api/fleet_api/tests.rs`. If the fix needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/EGRESS-RESPONSE-END-check-N -- <lane command>` (continue the numbering), awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
A new `egress_window_end_` test: with the reviewer's case (100 s left, a 160 s exchange grant, a 180 s backward step just after the gate read) a refresh that completes inside its allowance keeps its response; it fails on 18a4d0cb and passes after. The round-1 and round-2 tests still pass; `fleet`, `fleet_credentials`, `credential_sign_in` and `legacy` pass. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/EGRESS-RESPONSE-END/notes.md. End with the RESULT block, at most 6 lines.
</output>
