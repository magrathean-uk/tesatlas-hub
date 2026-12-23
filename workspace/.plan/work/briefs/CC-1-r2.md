# Brief CC-1 round 2 - charge session ledger and the baseline rule

<task>
Hub worktree from main (836529ed). Design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-CHARGE-CONTINUITY/design.md (adopted by the lead; read it whole, it is the specification). First of three tasks: section 4, "CC-1 Session ledger and the baseline rule". One outcome: every charge record's baseline comes from the session ledger (sections 2.1 to 2.4); the parked snapshot no longer sets the energy baseline (it still serves R70's battery, range, time and coordinates); the fee slot is computed and carried on `ProjectionCharge` as `continues_plug_in` but not yet read by billing. The parked branch task/CHARGE-SEGMENT-ENERGY-cse is reference only: do not merge it; its idle-vehicle hand-back event is dropped by the design.
</task>

<scope>
Round 2, same worktree and branch. Round 1 stopped on scope before code (notes: /Users/owner/dev/source/teslatlas-service/.plan/work/CC-1/notes.md). Lead ruling: option 1. Widen the scope to `src/sync/hub_pack/model.rs`, `src/storage/db/transaction_helpers.rs`, `src/import/source_db/projection.rs` and the test sites your notes list, for the new `ProjectionCharge` field `continues_plug_in: Option<bool>` with `#[serde(default, skip_serializing)]`, `None` outside the lifecycle (no wire or stored format changes in this task).
Files as the design's CC-1 entry: `src/runtime/lifecycle/models.rs`, `state_and_updates.rs`, `drive_and_charge.rs`, `projection.rs`, new `src/runtime/lifecycle/charge_continuity_tests.rs`, `src/runtime/lifecycle.rs` (module line), and an existing test that encodes R61a's mixed-source `moved` result (update it and name it in your notes). Decisions adopted with the design: the ledger replaces R61a's energy baseline everywhere; `K_ODO_MIXED_KM = 1.0` km (confirm from the stream and sparse parsers that it is at least twice the coarse sources' odometer step); a first row of 0.00 kWh still takes the plug-in's fee; a confirmed counter restart inside a row gives that row the fee. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/CC-1-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches. Never touch the Hub installed on this Mac or its data.
</instructions>

<acceptance>
Filter `charge_continuity_`: C01 to C26, C28, C29 and C30, each named `charge_continuity_cNN_...`, with energy and `continues_plug_in` asserted per row. Still passing: `lifecycle::charge_tests`, `lifecycle::energy_tests` (T3b and T5 unchanged), `b3_c1_a`, `b3_c2_a`, `cost_tests`, `lifecycle`, `handback`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/CC-1/notes.md: the ledger, the constant check, the updated old test, what CC-2 reads. End with the RESULT block, at most 8 lines.
</output>
