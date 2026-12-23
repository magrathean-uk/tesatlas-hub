# Brief STORAGE-T3a round 2 - repair after review

<task>
Same worktree and branch (task/STORAGE-T3a-t3a at 98ba14c2). Outcome: the six findings in /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-STORAGE-T3a/findings.md are closed as ruled below, each with a regression test in the `frozen_base_` filter. Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3a/notes.md.
</task>

<instructions>
Lead rulings, so you do not have to choose:
1. Finding 1 (P1): a hub_metadata row belongs to the frozen set when its key starts with `physical_v3_frozen_base`, whatever follows. Anything but the canonical `physical_v3_frozen_base:<lower-case hyphenated uuid>` is a damaged record: refuse, delete nothing. Test: a key with the colon replaced, value intact, successor head published, retention expired, then reclaim and directory backup: nothing unlinked or omitted.
2. Finding 2: evaluate the serving predicate inside the final insert transaction, and also before returning an existing record on the idempotent path. Test the closed-coverage change between scan and insert.
3. Finding 3: ownership is per table. The five dimension tables (`global_settings`, `car_settings`, `cars`, `addresses`, `geofences`) are source-owned whatever their ids; the Hub id range decides only for the six history tables. Bump the rule name (for example `hub-id-range/v2`) and keep one function that answers "is this row Hub-owned" for (table, id), because the next task calls it. Test an imported address with an id inside the Hub range.
4. Finding 4: add one integrity value over the record's other fields, checked by the strict reader, so a canonical one-digit change of `logical` (or any field) is refused at reference selection, backup and restore.
5. Finding 5, bounded: the error names the affected key, and `doctor` reports the damaged record and still prints its integrity check instead of exiting early. No new recovery command: the remedy stays a restore from a backup. Say so in the operator text.
6. Finding 6: leave `frozen_bases` out of the census JSON when the store has no frozen record.
Nothing else changes. Do not touch the hand-back publisher, importer, takeover, protocol or App.

Rules: /Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md. No subagents, lean reads, short TMPDIR. Build and test only in the lane shape of rule 2 with the runner at /Users/owner/dev/source/teslatlas-service/scripts/dev/run-worktree.sh; never plain cargo. Rules 13 and 14: one lane entry per verification, started as `run-job --timeout 1200 /Volumes/4TB/dev/jobs/teslatlas-service/STORAGE-T3a-r2-check-N -- <lane command>` and awaited with `~/.agents/skills/plan/scripts/wait.sh --timeout 1300 <folder>`; never wait for a slot in your session.
</instructions>

<acceptance>
One lane entry: `cargo check --locked --all-targets`, clippy `--all-targets -- -D warnings`, `cargo test --locked --lib` with the filters frozen_base_, catalogue_maintenance, storage_reclaim, kept_archive, design_later_60_ and the doctor or diagnostics tests you touched (each more than zero tests). The four repository gates pass. One commit per finding, with pathspecs. If the lane gave no slot: commit and report `status: done-unverified` with the commands not run.
</acceptance>

<output>
Append to /Users/owner/dev/source/teslatlas-service/.plan/work/STORAGE-T3a/notes.md a table (finding, fix, test) and the new ownership function's name and signature. End with the RESULT block, at most 10 lines.
</output>
