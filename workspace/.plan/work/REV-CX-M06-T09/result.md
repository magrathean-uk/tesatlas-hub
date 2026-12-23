## RESULT REV-CX-M06-T09
status: done
summary: verdict: changes-required
  reviewed: 2a69435
  Independent Codex review of the Claude-authored commit, with no previous review.
  Three blocking omissions in physical sync state.
  Read-only sandbox prevented saving findings.md and progress.md; findings follow inline.
changes: none
verification: PASS frozen HEAD and clean tree; git diff --check 21edb34...2a69435; verify-repository-layout.py; verify-provenance.py; verify-name-policy.py --strict; verify-own-code.py. No builds or tests run.
risks: Static correctness review; interruption/retry and real serving journeys were not executed; reported failing-first tests were not independently reproduced.
questions_for_g: none
### Findings

1. **Blocking - physical admission cursors are excluded from regeneration and verification.** `hub/src/storage/data_recovery/cursor_reissue.rs:41`, `:152` and `:283` inspect only generic manifests, heads and retired lineages. Both `pending_physical_v3_admissions.manifest_json` and `retained_physical_v3_admissions.manifest_json` also contain signed `SyncManifest.terminal_cursor` values. These retain the old HMAC after restore. A physical-only catalogue can therefore return at `:332` without generating any key despite holding signed state. The physical control response omits these embedded cursors, but the restored catalogue still violates the requested complete re-key invariant.
   **Required fix:** include both admission tables in signed-state detection, reissuance and verification. Update their derived manifest hashes, receipt identities and dependent references consistently: `hub/src/storage/db/physical_v3_admission.rs:1335` hashes the complete internal manifest, including its cursor. Preserve cursor claims and pack bytes. Add a physical-only restore regression and verify both current and retained admissions under the new key.

2. **Blocking - restored 1.4 delta transitions retain obsolete signatures and signed-manifest hashes.** `hub/src/storage/data_recovery/cursor_reissue.rs:346` finishes catalogue reissuance without updating `physical_v3_delta_transitions`. Its `receipt_json`, `base_manifest_signed_sha256` and `target_manifest_signed_sha256` remain bound to the old signing key. For an adjacent retained base presented with its new-key manifest SHA, `hub/src/api/server/hub_sync_v1.rs:862` detects the mismatch and returns 503 at `:875`, rather than a usable delta or a clear restart response. Old-key requests receive `unknown_base_receipt`; that does not repair the stored transition.
   **Required fix:** atomically re-sign the transition and refresh its manifest-hash bindings, including identity references changed by finding 1. Alternatively, invalidate the obsolete transition during restore so the existing signed `rebase_required` fallback applies. Add a restore regression covering the stored adjacent transition and its HTTP response.

3. **Blocking - restored prepared-map receipts become unavailable under the regenerated key.** `hub/src/storage/data_recovery/cursor_reissue.rs:346` also leaves `prepared_map_months.receipt_json` signed by the old key. `hub/src/sync/prepared_map.rs:813` checks the signature against the current key, so the restored receipt fails verification. Consequently `current_receipt` returns no receipt at `:1250`, and `current_pack` rejects its pack at `:1323`. A re-paired App receives 404 for previously available prepared artefacts until a later publication rebuilds them.
   **Required fix:** re-sign stored prepared receipts in staging, preserving their semantic contents and pack bytes, and reconcile source/artefact references affected by admission re-keying. Add a restore regression proving receipt and pack retrieval immediately after re-pairing, without another import.

Other acceptance observations:

- The implemented generic manifest, retired-lineage, head and schema 2.2 no-op paths preserve the reconstructed cursor claims. No-op source-witness cursor hashes are updated.
- Pre-backup and post-backup old HMAC cursors fail under the fresh key; old bearers are removed. The documentation explicitly requires re-pairing and a fresh snapshot.
- SQLite changes and no-op replacements occur inside staging before the single directory publication. No additional interruption defect was identified statically, apart from the omitted old-key state above.
- Key creation uses `getrandom::fill`, a 0600 file and a 0700 secrets directory. No new key logging or copying of old key material was found.
- Truly unsigned catalogues retain deferred key creation. The changed M06-T02 assertions correctly permit only the regenerated cursor key while retaining credential-exclusion checks.
- The new tests would detect removal of the regeneration call, but their fixture and cursor inventory omit the physical state in findings 1 to 3.
- No copied/adapted-code indication or new third-party attribution marker was found in the diff; the own-code check reported zero hits.
