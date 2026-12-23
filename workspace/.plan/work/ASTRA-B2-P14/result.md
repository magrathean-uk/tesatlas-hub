## RESULT ASTRA-B2-P14
status: done
summary: Part 14 has one pull request (#110) and three issues (#76, #77, #106). Decline #110: it only fixes a synthetic snapshot, a drive extended with no positions. With real data the raw positions watermark keeps the same handover gate. The fix also ignores Hub drives widened to hold the source drive's later positions. A repeat of the same import puts the raw maximum back, which Sentry also flagged. #76 and #77 are real but low, #106 is real and medium, and all three are fix before 1.0. The part left no questions for the owner, so the PROOFS block has a header and no lines.
changes: ../.plan/work/ASTRA-INTAKE/b2/part-14.md (58 lines); .plan/work/ASTRA-B2-P14/progress.md
verification: none (read-only review; no builds or tests run)
risks: #106's chance of happening on the owner's store depends on how many packs the imported base has, and nobody has measured that; the census task should report it before install. A fix for #77 will collide with PRs #62 and #94 in src/storage/db/physical_v3_admission.rs. I did not run #110's test; I read it as code.
questions_for_g: none
### Findings
| PR | severity | verdict | reason |
| --- | --- | --- | --- |
| #110 | medium claimed, low as read | decline | Positions watermark left raw (src/import/source_db/reader/open_session.rs:313, src/runtime/lifecycle/models.rs:338-343), so on real data the gate does not move. The source drive's later positions are kept and moved to the widened Hub drive (src/import/source_db/seam.rs:641,670,679), and this fix does not count that drive. A repeat import restores the raw value (src/import/source_db/importer.rs:1214, src/storage/db/import_finalization.rs:2330). It does not collide with main, the Fleet branch or other batch PRs. |

Issues:
- #76 (watermark advances to a discarded source drive): real; severity medium -> low, because nothing that reads the stored value misbehaves. Fix before 1.0 as the lead's "two values" rule: compute admitted reach for drives and positions from the seam plan on every promote path.
- #77 (interrupted import leaves the two sync routes on different history): real; severity medium -> low. The old head is signed and consistent, and re-running the same import republishes the physical head (importer.rs:1214-1248 -> src/import/source_db/importer/physical_route.rs:87). Fix before 1.0; it collides with PRs #62 and #94.
- #106 (collection stays blocked once a lineage is full): real, medium. The M08-T20 storage design has no task to replace a full lineage atomically; it needs a new task there. Fix before 1.0; if the census shows headroom under about 64 packs, move it to before install.

Questions for the owner: none left. The lead already set both rules, and the two cross-part questions go to the Part 13 and 15 readers.

PROOFS
(no land or land-with-change lines)
