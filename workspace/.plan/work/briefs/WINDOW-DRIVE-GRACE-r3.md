# Brief WINDOW-DRIVE-GRACE round 3 - simpler approach after the review cap

<task>
Same worktree and branch (task/WINDOW-DRIVE-GRACE-wdg at 95aa3a2e). Two review rounds are spent. The re-check (/Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-WINDOW-DRIVE-GRACE/findings.md) still finds a P1 and five P2s, all rooted in held permits following a moving, lease-renewed deadline. Lead decision: change the approach to one with less surface. Outcome: a window whose signed end arrives while the recorded drive is open stays open past the end, never past the signed grace, and closes as soon as the controller sees that drive end; a window without a grace behaves exactly as on main 4173bbbd. Opus because this is the authority boundary for live collection.
</task>

<instructions>
The new approach:
1. Held permits never move. Revert the round 2 commits that made held request and stream permits follow the gate (8a78141f, 0bf4b4ae, 52913f2d; `git revert`, never rebase) and drop the 60 s confirmation leases and their renewals (8cba9758's lease part). A run or stream that holds a permit when the signed end arrives ends at the signed end, exactly as on main.
2. At the signed end the controller takes one fresh reading. If the recorded qualifying drive is open (keep a9c00e85 and 57657d9d: the recorded drive, live inherited drives qualify), the gate's deadline becomes the signed grace end, once, and the supervisor starts one new run straight away (no backoff) with a permit whose deadline is the grace end. Otherwise the window closes at the signed end as today.
3. In grace the controller checks the recorded drive on every tick; when it has closed, or the reading fails, the window closes at once through the normal close (the gate's close already cancels every permit). The grace end is the hard bound either way.
4. Keep and finish the journal (c7e8d993): the grace entry and an observed grace end are journaled before the gate acts (review finding 5: an expiry seen through a held permit must reach the journal before the refusal). On restart, adopt the grace journal before computing the restart gap (new P2 3), and resume a grace only if the journal shows it entered, its end was not observed and both clocks are before the grace end.
5. Hand-back coverage reaches the actual close time in every close path, including an operator close before the controller's first grace tick (new P2 2).
6. Keep 902a2245 (checked arithmetic) and the grant, issuer and status parts of round 1.
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh, and set a short TMPDIR inside the lane command (`export TMPDIR=/private/tmp/wdg$$; mkdir -p "$TMPDIR"`): the collector tests bind Unix sockets whose path must stay under 104 bytes. Lane entries as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/WDG-r3-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; run `cargo check --locked --all-targets` as soon as the code is written; no slot: commit and report `status: done-unverified`. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters drive_grace_, collection_window, window_resume, collector_resilience, fleet_admission, import_seam_coverage, seam_repair_handback, p05_f04, inherited_drive (each more than zero tests). `drive_grace_` must prove: a run holding a permit at the signed end stops then; one new run starts in grace when the recorded drive is open; the window closes within one tick of that drive closing, on a failed reading, and at the grace end; an operator close in grace hands back coverage to the close; restart in grace before the first tick adopts the journal before the gap. Four repository gates pass. One commit per numbered point with pathspecs; notes updated with the new design.
</acceptance>

<output>
End with the RESULT block, at most 10 lines.
</output>
