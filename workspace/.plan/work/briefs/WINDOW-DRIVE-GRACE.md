# Brief WINDOW-DRIVE-GRACE - a window that ends during a drive stays open until the drive ends

<task>
Hub worktree from main 4173bbbd. Outcome: a collection window whose signed end arrives while the car is driving stays open until that drive ends, bounded by a drive grace that is part of the signed grant; with no grace in the grant, behaviour is exactly today's. Opus because this changes a code-enforced authority boundary (the window gate) and the signed grant format.
</task>

<context>
Why: G's drive (<drive-date-and-times>) was cut when window 1 reached its signed end; the manager ruled that a window ending during a drive must stay open until the drive ends. The issuer refuses a new grant that starts within 15 minutes (`GRANT_GAP_SECONDS`, src/collection/window.rs) of an earlier grant's `expires_at` (src/collection/window/issuer.rs about line 419), and `WINDOW_CEILING_SECONDS` caps a window at 4 h (grant.rs). Expiry close is in src/collection/window/controller.rs (`tick`, `begin_close(.., CloseReason::Expired, ..)`, resume at about line 1286-1305); the gate re-checks the deadline itself. The car's activity state, including `Driving` and the open drive, is in src/collection/current_state.rs and current_state/summary_fields.rs.
</context>

<scope>
Lead decisions, so you do not have to choose:
1. Grant body: optional `drive_grace_seconds`, 0 to 3600, absent means 0, covered by the signature like every other field. Grants without it, already issued or stored, verify and behave as today. Issuer CLI: `window issue --drive-grace-seconds N`.
2. The 4 h ceiling applies to `expires_at - starts_at` as now; the grace is separate (absolute bound `expires_at + drive_grace_seconds`).
3. Issuer overlap: a reservation occupies `[starts_at, expires_at + drive_grace_seconds + GRANT_GAP_SECONDS)`.
4. At `expires_at`, if the car is driving by the collector's current state (an open drive), the window stays open in a drive grace; it closes with the normal expiry close and hand-back when the drive ends (the open drive closes) or at `expires_at + drive_grace_seconds`, whichever is first. Not driving at `expires_at`: close at `expires_at` as today. The gate's hard deadline moves to the grace end only while in grace; a missed tick cannot extend past the grace end; unknown activity fails closed (close at `expires_at`).
5. Restart or resume after `expires_at`: resume the grace only if the window was already in grace and the grace end is in the future; otherwise close as today.
6. `window status` shows whether the window is in drive grace and the grace end; close reason stays `expired` (add a detail field if useful). No App or protocol change.
Files: src/collection/window.rs, src/collection/window/*, the window CLI in src/runtime/operator/cli.rs (and trust.rs only if the grant parser lives there), the minimum read access to the current activity state, and tests. Nothing in storage, import or sync.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Rules 13 and 14: one lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/WINDOW-DRIVE-GRACE-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; never wait for a slot in your session (no slot: commit, report done-unverified). Tests first for the grant round trip and the expiry decision. Write a short design note (state machine, gate deadline, resume) in your notes before the code.
</instructions>

<acceptance>
New filter `drive_grace_` (more than zero tests): grant with and without the field round-trips and verifies, an old stored grant still opens; out-of-range grace refused; issuer overlap counts the grace; expiry while driving stays open and closes at drive end with a hand-back; closes at the grace end while still driving; not driving at expiry closes at expiry; unknown activity closes at expiry; restart in grace resumes, restart after the grace end closes; status shows the grace. Existing window tests pass (run the window module's test filters by name). `cargo check --locked --all-targets`, clippy `-D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
Notes: /Users/owner/dev/source/teslatlas-service/.plan/work/WINDOW-DRIVE-GRACE/notes.md (design note, then what changed). End with the RESULT block.
</output>
