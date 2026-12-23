## RESULT REV2-CX-M06-T09
status: done
summary: verdict: approve
  reviewed: 6d456ce
  All three original blocking findings are closed; no blocking regression found in 07c87b9...6d456ce.
  Enforced read-only sandbox prevented saving findings.md and progress.md; findings follow inline.
changes: none
verification: PASS frozen HEAD and clean tree; git diff --check 07c87b9...6d456ce; verify-repository-layout.py; verify-provenance.py; verify-name-policy.py --strict; verify-own-code.py. No builds or tests run.
risks: Author-reported test results were not independently reproduced; coordinator's full library suite remains outstanding; seam integration must compare its tables against M06-T16/notes.md.
questions_for_g: none
### Findings

1. **Non-blocking - original finding 1 closed.** `hub/src/storage/data_recovery/cursor_reissue/physical.rs:88`, `:154`, `:345` and `:409` detect physical-only state, re-sign pending and retained admissions, recompute their identities and verify the new cursors. Claims and snapshot pack bytes remain unchanged. Retained pack references are renamed; delta references are deleted; prepared references are replaced in the same transaction. **Required fix: none.**

2. **Non-blocking - original finding 2 closed.** `hub/src/storage/data_recovery/cursor_reissue/physical.rs:309` deletes both delta tables before admission identities change. At `hub/src/api/server/hub_sync_v1.rs:856`, an absent adjacent transition falls through to the signed 409 at `:909`; older valid retained bases reach that fallback directly. This is the documented fallback in `hub/protocol/profiles/hub-sync-v1/1.4.0/profile.json:12`. No remaining table references the deleted transitions. **Required fix: none.**

3. **Non-blocking - pre-restore receipt IDs receive an unsigned error.** `hub/src/api/server/hub_sync_v1.rs:808` and `:1017` return 422 `unknown_base_receipt`, rather than a signed restart. The signed 409 applies to a retained base presented with its new identity. This distinction matters, but matches the frozen protocol's explicit unsigned-422 rule at `hub/protocol/profiles/hub-sync-v1/1.3.0/profile.json:63`; it produces neither a 503 nor a silent mismatch. **Required fix: none under the existing protocol.**

4. **Non-blocking - original finding 3 closed.** `hub/src/sync/prepared_map/restore_rekey.rs:63` rebuilds current prepared packs with the renamed identities, preserves month and tile contents, and signs replacement receipts. `hub/src/storage/data_recovery/cursor_reissue/physical.rs:315` installs their catalogue rows. Both receipt delivery (`hub/src/sync/prepared_map.rs:1239`) and pack delivery (`:1259`) require the current public pending head, so deleted older prepared months were not served. **Required fix: none.**

5. **Non-blocking - staging preserves publication atomicity.** Catalogue mutations share the IMMEDIATE transaction at `hub/src/storage/data_recovery/cursor_reissue.rs:157`. Key and pack creation occur beforehand inside private staging; verification completes before publication at `hub/src/storage/data_recovery.rs:631`. The no-replacement rename at `:329` publishes the complete tree. No new interruption gap was found. **Required fix: none.**

6. **Non-blocking - regression tests remain effective.** `hub/src/storage/data_recovery/tests/m06_t16.rs:391`, `:516` and `:587` exercise real backup/restore and production readers or routers. Assertions independently check cursor claims, receipt derivation, pack preservation, signed restart verification and immediate prepared receipt/pack delivery. They would catch recurrence of the three omissions. **Required fix: none.**

7. **Non-blocking - orphan packs are harmless to serving correctness.** `hub/src/api/server.rs:2198` resolves packs through catalogue entries; deleted delta and prepared entries cannot authorise their old files. Backup admission also ignores orphan files, covered by `hub/src/storage/data_recovery/tests.rs:671`. The remaining consequence is disk usage until existing repair removes them. **Required fix: none for this batch.**

8. **Non-blocking - DEC-070 rule 1.** No copied/adapted-code indication or new third-party attribution marker was found in the diff. The own-code gate reported zero hits. **Required fix: none.**

For the backlog: no new findings on unchanged code. Existing orphan-pack repair remains applicable.
