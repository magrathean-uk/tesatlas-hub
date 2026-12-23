# Brief ISS106a - the collector stays up at a full import lineage and asks for recovery

<task>
Hub worktree from integ/20261121d (a57b78d5: main 6e81ab76 plus STREAM-PACE, WINDOW-DRIVE-GRACE and M03-T27a; it lands on main after tonight's suite). First of three serial tasks for issue #106 (design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-ISS106/design.md; read "Decisions", "Mechanism" and the ISS106a entry under "Tasks"). One outcome: at a full compatibility import lineage the collector run keeps consuming its stream, the outbox shows `lineage_capacity_exhausted`, a rebase request names the head, and the old head keeps serving.
</task>

<scope>
Files: `src/collection/collector/owner_supervision.rs`, `src/storage/db/v2_lineage_rebase.rs` (new; the request only), `src/storage/db.rs`, `src/runtime/operator/authority.rs`, `src/collection/window/controller.rs`, `src/storage/db/tests/lineage_rebase.rs` (new), `provenance-manifest.json`. No fold, no new base and no swap: those are ISS106b and ISS106c. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1500 /Volumes/4TB/dev/jobs/teslatlas-service/ISS106a-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1600 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
New filter `design_later_106_a_` (more than zero tests): the issue's 512-pack rig (`observations_and_import_setup.rs:640`) with a closed window and a queued mutation returns Ok and the run continues; 505 to 511 packs make no request and still publish; a refused record for the same head is kept; the supervisor predicate spawns only when due and idle. Still passing: `live_delta_`, `compatibility_import_successor_rejects_pack_513_and_preserves_exact_limit`, `handback`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/ISS106a/notes.md: the request record's shape, where ISS106b picks it up, and the tests. End with the RESULT block, at most 8 lines.
</output>
