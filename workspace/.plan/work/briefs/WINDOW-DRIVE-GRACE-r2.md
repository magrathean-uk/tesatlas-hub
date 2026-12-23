# Brief WINDOW-DRIVE-GRACE round 2 - make the grace real and fail closed

<task>
Same worktree and branch (task/WINDOW-DRIVE-GRACE-wdg at 1da0d422). Close the findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-WINDOW-DRIVE-GRACE/findings.md as ruled below, each with a test in `drive_grace_`. Earlier design and notes: /Users/owner/dev/source/teslatlas-service/.plan/work/WINDOW-DRIVE-GRACE/notes.md. Opus because the window gate is the authority for live collection.
</task>

<instructions>
Lead rulings:
1. Finding 3 first (the feature must work end to end): a collection run or live stream that holds a permit when the gate enters grace follows the gate's current deadline (renewable permit or a permit that reads the gate's deadline), so it keeps collecting through the grace and stops at the grace end or the drive end. Prove it through the real supervisor and collector path, not the fake slot: a run started before expiry is still collecting after expiry while the qualifying drive is open, and exits at the drive end with the hand-back covering what it collected. No failure backoff may eat the grace.
2. Finding 1: the grace never rests on stale activity. At expiry the gate grants nothing new until a confirmation taken at or after expiry says the qualifying drive is open. In grace, permits are short (no longer than 60 s past the last confirmation, never past the grace end) and the controller re-confirms on every tick; a failed or missing confirmation ends the grace at once. The hand-back covers exactly what was collected.
3. Finding 2: at grace entry record the qualifying vehicle and drive (in the persisted window state and the ledger line); the grace ends when that drive closes, whatever other drives do; resume requires that same drive to be open.
4. Finding 4: a drive inherited from an import that the live collector is extending (its lifecycle row is open and live) qualifies, whatever its id range; use the lifecycle's own notion of a live open drive, not the id range alone.
5. Finding 5: persist the observed grace end (close intent) before the gate refuses, or make resume refuse a grace when the wall clock reads earlier than the last persisted observation; take the smaller of the two.
6. Finding 7: issuer and grant use checked arithmetic for end plus grace plus gap; an overflow is refused as an invalid expiry.
7. Finding 6 (`observe`): out of scope; record it in the notes.
No App or protocol change.

Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/WINDOW-DRIVE-GRACE-r2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; no slot: commit and report done-unverified. Never push, merge or switch branches.
</instructions>

<acceptance>
One lane entry on the final commit: check --all-targets, clippy --all-targets -D warnings, `cargo test --locked --lib` filters drive_grace_, collection_window, window_resume, owner_supervision (or the collector supervision filter that runs the real path; name it), fleet_admission, import_seam_coverage, seam_repair_handback. Four repository gates pass. One commit per ruling with pathspecs. Append a table (finding, fix, test) to the notes.
</acceptance>

<output>
End with the RESULT block.
</output>
