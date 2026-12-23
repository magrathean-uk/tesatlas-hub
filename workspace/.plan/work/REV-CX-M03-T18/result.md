## RESULT REV-CX-M03-T18
status: done
summary: verdict: changes-required
  reviewed: c46b9ec
  All three earlier findings are closed. One new blocking correctness fault remains.
changes: none
verification: PASS - frozen HEAD and clean worktree; git diff --check; strict name-policy, provenance and own-code checks. No builds or tests run.
risks: Read-only sandbox prevented saving findings.md and progress.md; complete findings supplied below. Behaviour assessed by static tracing.
questions_for_g: none

### Findings

1. **Blocking - promotion restores the wrong activity phase.** At `src/storage/db/transaction_helpers.rs:258`, a retained Hub charge is restored alongside any source drive adopted by seeding, then `:262` overwrites the seeded phase with the previous phase. A charge left open at handback followed by an import containing a newer open drive therefore persists both sessions with phase `Charging`. The seeding policy gives the drive precedence (`src/runtime/lifecycle/models.rs:364`), and the current-state API directly serves the incorrect persisted phase (`src/collection/current_state/summary_fields.rs:590`). It remains incorrect until collection runs again.
   **Smallest fix:** determine the phase after assembling the final retained and imported session state; do not unconditionally restore `previous.phase`.
   **Regression test:** retain a Hub open charge with samples, stage a source open drive, and publish twice. Assert the drive is adopted, charge samples survive once, and persisted and served activity are `Driving` on both publications. Existing new tests stage empty open sessions and miss this combination.

2. **Non-blocking for this repair - retained sessions can remain unpublished indefinitely.** The kept branches at `src/storage/db/transaction_helpers.rs:695` and `:1462` leave sessions and children provisional. Promotion also suppresses an incoming same-kind open session while the retained one stands (`:296`, `:322`). Thus historical coverage alone does not establish that the retained session is still current. This is a separate lifecycle handback omission; preserving these rows closes the reviewed data-loss faults.
   **Required follow-up:** close sessions at their last evidence through the lifecycle when handing back coverage. The author’s controller and admission call sites are appropriate entry points; restored-window sealing must receive equivalent handling.
   **Regression test:** hand back mid-drive and mid-charge, never collect again, then import disjoint later sessions repeatedly. Assert the former sessions and children reach materialisation and delivery exactly once. Repeat after restore.

The three previous findings, judged against their original scope:

| Earlier finding | Status | Regression would fail with its fix reverted |
|---|---|---|
| T11 F1: v79 refusal after credential alteration | Closed | Yes: `seam_repair_store_refused_v79_store_is_unchanged_twice` detects the added column/schema change. |
| T15 F1: open-drive positions lost at handback | Closed | Yes: the handback and restore tests detect missing positions; the restore test also detects the excluded final instant. |
| T15 F2: inherited ownership forgotten without positions | Closed | Yes: `seam_repair_store_inherited_drive_stays_the_hubs_on_replay` detects reclassification and shortening on replay. |

These reversal judgements are static; the coordinator’s failing-first results were not rerun.

Charge settlement, sample reparenting, restore coverage and inherited-charge replay otherwise satisfy the stated repair guarantees. No suspicious copying, adaptation or foreign attribution marker was found in the diff. TeslaMate source was not opened.
