## RESULT EXPLAIN-PUBLICATION-COST
status: done
summary: The hand-back publication runs once at every service start and after every window close. When the 1.4 head is refused, it does four full `integrity_check`s of the kept stage, hashes and decodes every pack of both heads, and rewrites a full new snapshot of the whole history.
 Recommendation: change. Verify the kept stage once and each pack once, run the thread at background priority, and cut the app's Start `preflight` to readiness if it runs `catalogue_check`.
 Leave the full rewrite per window close for a later design, and schema-review dropping the duplicate 752 MB `UNIQUE` index on the state table.
changes: none in the repository; wrote notes.md in the brief's folder and progress.md in hub/.plan/work/EXPLAIN-PUBLICATION-COST/ (outside the repository)
verification: none run (read-only code reading, plus read-only parsing of samples.jsonl)
risks: Which process the 11:06 and 11:27 busy threads belonged to is not established (the service's own hand-back thread fits best, but the app's Start `preflight` also runs `catalogue_check`).
 The 250 MiB peak and the 1,080 packs are explained by inference only; the head's chunk count is not in the brief.
 Whether a collector tick waited on the publication gate during period 1 was not traced.
questions_for_g: none
### Findings
- **Check at start:** no `PRAGMA quick_check` or `integrity_check` of `hub.sqlite` runs in the service. `HubStore::initialize` and the serve preflight run none, and `readiness_check` skips it on purpose (`src/storage/db/maintenance.rs:1037-1043`). `catalogue_check` (quick_check plus hashing every referenced pack) runs only in the CLI verbs `doctor`, `preflight`, `repair`, backup and restore. The app calls `preflight` before Start (`HubController.swift:2871`, 30 s timeout) and `doctor` in the diagnostics report.
- **Trigger and outcomes:** the hand-back runs at service start, after each window close, after a coverage reconcile and after an observation (`src/runtime/operator/authority.rs:579,585,592,706`). It runs on a plain thread named `hub-handback-publication`, started before the operator channel and API, so serving continues. `Published(Rotation)` means a new full head replaced a public prior head. The other outcomes are `Current`, `Restates`, `Withheld` and `Pruned`.
- **Why the head is refused:** it is bound to the coverage digest it was planned with. The reboot closed window 9, which changed that digest, so every window close forces a full re-plan.
- **What it does per run:**
  - **On the kept stage:** four full `integrity_check`s, two hashes of every row, one byte copy and a plan pass over all positions.
  - **On the current head:** a hash of every pack file.
  - **On the new snapshot:** each chunk is built, `VACUUM`ed, integrity-checked, compressed and verified.
  - **On both heads:** the changed-set compare decodes every pack with two `integrity_check`s each, into a scratch database with `temp_store=MEMORY`.
  - **Afterwards:** up to 64 delta packs, then the catalogue swap, with the prior head kept for 24 hours.
- **Period 1 samples:** footprint was flat at 66.7 MiB from 09:50:03 to about 09:58:33, then rose to about 250 MiB from 09:59:24 to 10:00:03, and fell back by 10:01. The lifetime peak was already 252.9 MiB at the first sample. The 1,080 new packs match a full new head plus delta packs, with the old head retained.
- **What the cost grows with:** the positions in the whole imported history (the stage) and the number of chunks. It does not depend on store size at start, positions in the window, or (beyond a linear pass per vehicle) the number of cars. Disk grows by one full head per window close.
- **`import_projection_state_rows` (1,207 MB) and its automatic index (752 MB):** nothing reads them at start. They are read at import, and at hand-back only for drive and charge ids. The bulk rows are needed only by a later import. The index duplicates the primary key through `UNIQUE(vehicle_id, entity, entity_id)`.
- **What waits:** the hand-back holds the publication gate for its whole run. The collector's commit of ticks with snapshots, the receiver and imports wait on it. Backup and repair are refused at once. The read API, the operator channel and SQLite readers do not use the gate. The phone has no 1.4 base from the close until the publication ends. Killing the service mid-run discards the work, so each start repeats it.
- **Intended or more than needed:** the full stage check is intentional (`stage.rs:818-820`), and not scanning at start is deliberate. I found no decision text for four repeats in one hand-back. A lighter rule loses nothing at start. For the stage, one check plus the recorded logical digest keeps the protection.
- **Cheapest lab confirmation:** use a synthetic history at three sizes in a standalone lab Hub, close a window, and sample CPU and footprint. Time `integrity_check` against `quick_check` on a copy of the kept stage. On the owner's Mac, check the thread name in the existing sample and the 11:27 `handback publication ... outcome=` log line.
