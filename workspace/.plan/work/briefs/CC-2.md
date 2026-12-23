# Brief CC-2 - the session fee follows the stored row flag

<task>
New hub worktree from task/CC-1-cc1 (a8baf7d4: main 836529ed plus CC-1, the charge session ledger that sets every baseline and carries `continues_plug_in` on `ProjectionCharge`; the lead's lane passed check, clippy and lifecycle, handback, cost_tests and the 29 `charge_continuity_` cases; notes /Users/owner/dev/source/teslatlas-service/.plan/work/CC-1/notes.md). Design: /Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-CHARGE-CONTINUITY/design.md, sections 2.5 and the CC-2 entry. One outcome: live close and retroactive fill waive the session fee exactly when the row's `continues_plug_in` is true; a row with `NULL` (written before this change) falls back to today's inference.
</task>

<scope>
Files: a migration adding the nullable column to the Hub charge table (the next schema rung; follow how rung 83 was added, including the admitted-version lists in `src/storage/db/store_opening.rs` and the upgrade tests, so a v83 store upgrades and the read-only and migration-candidate openers stay correct), the charge upsert in `src/storage/db/geofences_and_terrain.rs` (near 1271), close (near 1222) and fill (near 1342), `src/runtime/lifecycle/models.rs` (`charge_continues_plug_in_from` takes the flag first), storage tests. Pack bytes and the 1.4 physical row bytes stay unchanged. If the outcome needs another file, stop and report `status: blocked` with file and line.
</scope>

<instructions>
Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md (rule 17 for the TMPDIR). No subagents, lean reads. Tests first. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. One lane entry per verification as `run-job --timeout 1800 /Volumes/4TB/dev/jobs/teslatlas-service/CC-2-check-N -- <lane command>`, awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1900 <folder>`; never wait for a slot in your session (no slot: commit and report `status: done-unverified` with the commands not run). Never push, merge or switch branches.
</instructions>

<acceptance>
Tests: C07 fee on live close and on fill (DC per-kWh tariff, £2 fee, both windows inside the fence: £2 in total), C01 and C17 (£2 in total), C06 and C13 (£4), an old row with `NULL` (inference unchanged), pack and 1.4 physical row bytes unchanged, a v83 store upgrades to the new rung with its rows intact. Still passing: `charge_continuity_`, `lifecycle`, `cost_tests`, `geofence`, `migration`, `store_opening`, `upgrade_start_checks`, `setup_marker`, `handback`. `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings` and the four repository gates pass. Commits with pathspecs.
</acceptance>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/CC-2/notes.md: the rung, the upgrade path, the fee rule. End with the RESULT block, at most 8 lines.
</output>
