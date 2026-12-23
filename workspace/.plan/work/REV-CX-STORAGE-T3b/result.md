## RESULT REV-CX-STORAGE-T3b
status: done
summary: Changes required. Reviewed `5358a27c..76e1f4d6` and recorded nine findings. The lane can serve incomplete history or permanently withhold a valid head. Static review only.
changes: `.plan/work/REV-CX-STORAGE-T3b/findings.md`, `.plan/work/REV-CX-STORAGE-T3b/progress.md`
verification: `git rev-parse --verify task/STORAGE-T3b-t3b` passed at `76e1f4d6`. `git diff --check 5358a27c..76e1f4d6` passed. No build, test or App run.
risks: Missing seam dependencies can drop history. An ordinary hand-back can strand phone sync. A restart after the revision stamp can report success while the head remains withheld.
questions_for_g: none

### Findings

- **P1** `hub/src/import/source_db/importer/physical_takeover.rs:792` — Deleting a Hub winner can make the raw path require a source session absent from the frozen packs. The lane can serve a head missing both sessions.
- **P1** `hub/src/import/source_db/importer/physical_takeover.rs:399` — A window opening 30 seconds after the last imported row can permanently withhold the head even though the sessions do not overlap.
- **P2** `hub/src/import/source_db/importer/physical_takeover.rs:798` — The phone can receive a position the raw path removes or a drive whose bounds exclude its own position. Reuse the Hub-side seam rules once independence is proved.
- **P2** `hub/src/import/source_db/importer/physical_takeover.rs:528` — A supported cost edit can leave an inherited charge stale. Deleting its frozen anchor can also leave a dangling position reference.
- **P2** `hub/src/import/source_db/importer/physical_takeover.rs:657` — A concurrent hand-back can bind old row inputs to new coverage and keep the new drive out of the served head.
- **P2** `hub/src/import/source_db/importer/physical_takeover.rs:667` — A kill after stamping a candidate can leave retry returning `Unchanged` for a head the revision still refuses.
- **P2** `hub/src/import/source_db/importer/physical_takeover.rs:644` — Fast paths can report success after a frozen-only pack is lost or damaged.
- **P2** `hub/src/import/source_db/importer/physical_takeover.rs:706` — A hard kill leaves an owned stage outside existing reclaim. Repeated kills can exhaust scratch space.
- **P3** `hub/src/import/source_db/importer/physical_takeover.rs:671` — An unchanged hand-back skips retrying a failed prepared month.

The static trace found no kept-file reads in the lane. The report records the freeze conditions and why a quiet interval alone cannot make later corrections or deletions safe. `.plan/work/REV-CX-STORAGE-T3b/findings.md`
