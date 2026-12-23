# PLAN-AUDIT: the true open task list

Read-only audit. Hub main is 6e81ab76 (1554 commits); integration branch integ/20261121d (a57b78d5) holds STREAM-PACE, WINDOW-DRIVE-GRACE and M03-T27a, not yet on main. Evidence is `git -C hub log main` (subjects, `--grep`, `merge-base --is-ancestor`) plus `.plan/work/*` folders. M02 and M07 have no open row. Line format: id; outcome; files; depends on; needs G / phone / takeover (why); size; evidence open.

## 1. Open tasks (40)

### 1a. Already known open (listed, not re-derived)
- ISS106a; collector stays up at a full import lineage and asks for rebase; owner_supervision.rs, v2_lineage_rebase.rs (new), db.rs, authority.rs, controller.rs, tests/lineage_rebase.rs; none; no; M; lane running on a57b78d5, no commit.
- ISS106b; exact fresh base from the lineage fold; v2_lineage_rebase.rs, hub_pack/lineage_fold.rs (new), validation_helpers.rs, errors.rs; ISS106a; no; M (Opus); no commit.
- ISS106c; swap and end-to-end recovery of issue #106; v2_lineage_rebase.rs, import_finalization/lineage_retirement.rs, authority.rs; ISS106b; no; M; no commit.
- M03-T27b; bind raw-stage heads to the repair layer; physical_route.rs, physical_v3_admission.rs, drive_repair.rs, drive_repair/head_layer.rs; M03-T27a on main; no (takeover half waits for STORAGE-T3b, DEC-254); M; lane running, no commit.
- M03-T27c; apply and undo a repair batch end to end; drive_repair.rs, drive_repair/apply.rs; T27b; no; L; none.
- M03-T27d; repairs kept or superseded at every import commit; base_publication.rs, import_publication.rs, importer.rs; T27c; no; M; none.
- M03-T27e; repairs survive backup, restore, reclaim; drive_repair.rs, data_recovery/tests; T27d; no; S; none.
- M03-T28a; monthly repair scheduler in the service; runtime/broken_drive_repair.rs (new), dispatch.rs; T27e; no (automatic stays off until the phone witness); M; none.
- M03-T28b; owner-channel controls and fixture journey; operator/{channel,authority,admission,cli}.rs, control.rs; T28a; no (Tier A); M; none.
- M03-T28c; History repairs panel in the app; HubMaintenance.swift, HistoryRepairsView.swift (new), strings; T28b; phone witness belongs to the App session; M; none.
- M09-T07; live takeover acceptance; no files (receipt); STORAGE-T3 chain, M09-T14; yes (reserved to G); S; no receipt folder.
- Release (tag, announcement); no files; M08-T07; yes (reserved to G); S.

### 1b. Landing of finished work (not on main)
- WINDOW-DRIVE-GRACE; drive grace signed into the window, latch at end; window/{controller,gate,supervisor}.rs; none; no (night suite from 00:20); S (landing only); 7ad5b13b only on integ/20261121d.
- STREAM-PACE; queued stream frames and stop gap honest; collection/tesla_stream, collector read loop; none; no; S; 69eb6a4f only on integ.
- M03-T27a; pure repair layer; import/broken_drive_repair/layer.rs; M03-T26 (landed); no; S; bd908c4a only on integ.

### 1c. BACKLOG named sections
- EGRESS-RESPONSE-END; recheck the window when a Fleet response completes, drop a body ending after the end; api/fleet_api/egress.rs; integ landing; no; S; lane on a57b78d5, no commit.
- WINDOW-GRACE-EDGES; six edge fixes (end-of-drive probe permits, gap end at the tick, grace refusal after clock correction, journal before waking held permits, successor grant, corrected clock); controller.rs, supervisor.rs, gate.rs; ISS106a (shared controller.rs), integ landing; no; M (split in two: controller+supervisor, gate); no commit.
- STREAM-STOP-ALLOWANCE; plumb the real stop allowance through slot.stop; operator/authority.rs:802, supervisor; ISS106a (shared authority.rs), STREAM-PACE; no; S; no commit.
- FIX-UPGRADE-RO2; Start preflight and never-configured check admit older-schema Hub; platform/start_preflight.rs:100, macos_launch_agent.rs:109 (main still calls open_read_only at both); none; no; M; branch task/FIX-UPGRADE-RO2-ro2 at eb7d7e4c is partial, one failing test (migration_final_snapshot_after_initial_base_is_servable), not on main.

### 1d. BACKLOG "Now"
- NOW-1; refuse an unreadable catalogue beside a keyring; storage/setup_marker.rs (`Err(_) => Ok(())` at about line 192 still passes it); none; no; S; no commit.
- NOW-2; self-recover an orphan keyring beside a never-configured catalogue; storage/setup_marker.rs, start path; NOW-1 (same file); no; M; no commit names it (git grep for orphan keyring finds nothing).
- NOW-4; Go toolchain under the project toolchain folder; machine config; none; yes (machine change, ask the manager chat first); S; not done.
- NOW-5; cleanup candidates (umbrella strays, stale entries, lab leftovers); CLEANUP.md, `.clean-development.json`, lab; none; yes (each needs G's yes, Trash route); S; not done.
- NOW-6; docs drift; hub/Cargo.toml (rust-version "1.98" vs 1.98.1), hub/AGENTS.md:26 ("becomes"), docs/development/ENVIRONMENT.md; none; no; S; Cargo.toml and AGENTS.md still drifted on main.
- NOW-7; align scripts/dev/run-worktree.sh with the Plan Creator worktree root; scripts/dev/run-worktree.sh; none; no; S; script still names teslatlas-hub.
- Not open: the handback open-session item is M03-T20 (landed, 4 commits).

### 1e. Milestone rows still open
- M03-T07; re-measure the import on the accepted build; receipt only; final commit installed; yes (G's store and Mac); M; no work folder.
- M04-T04; live journey 1 and S2b measurements; work/M04-T04 (measure.sh, windows.md); none; yes (G drives in an approved window; daily windows ran, no receipt); M; no receipt.
- M06-T05; backup and replacement-host restore journey; receipt; none; yes (G-approved window, re-pairing his phone); M; no work folder.
- M08-T02; build the beta app at the final commit; none; integ landed; no; S; no work folder (builds exist only as install builds).
- M08-T03; journey 4 in the macOS 13 guest; receipt; M08-T02; no (guest on the built-in display); M; no work folder.
- M08-T04; windows beside TeslaMate (H3); receipt; none; yes (G drives); M; daily compares exist, no receipt.
- M08-T05; final-commit gates and receipt re-validation; none; all landings, FLAKE-TIMING; no; M; no work folder.
- M08-T06; independent acceptance of journeys 1, 2, 4, 5, 6; none; T03 to T05; partly (phone journeys); M; no work folder.
- M08-T07; release gate (astra); none; T06; no for the gate, yes for the release; M.
- M08-T14; rename workspace, Mac folders and remaining repos (DEC-160); machine paths; a quiet point with no lanes; no; M; workspace folder is still teslatlas-service; only the hub repo was renamed (DEC-184).
- M08-T24 remainder; direct NSAlert sites not shown reached by tests; app sources; none; no; S; row text says "Open".
- M09-T14; Fleet sign-in pilot on G's registration; receipt; M09-T09, T11, T12 (all landed); yes (his Tesla sign-in); S; no work folder.

### 1f. M05 closing tasks (new, from section 2)
- M05-T03 (re-run); other-vendor own-code check at a frozen later commit incl. area 8; .plan/work/REV-M05-OWN/**; frozen commit after integration; no; M; only the 10 Nov pass at 4f98f22 exists.
- M05-T09 (new); fill the DEC-070 column in the gap list and record the rule-1 exclusion DEC (areas 9, 10, 12, 14); .plan/work/M05-T01/gap-list.md, DECISIONS.md; none; no; S; gap-list.md has 0 DEC-070 hits.
- M05-T10 (new); apply DEC-158 changelog line, rerun the four gates; hub/docs/legal/changelog.md, provenance-manifest.json; M05-T03 re-run; no (G said "Legal: yes", DEC-158); S; line absent on main.

Held, not counted: STORAGE-T3b, T3c, T3d (DEC-254; branch STORAGE-T3b-t3b at 76e1f4d6 unmerged; Codex found two design-level P1s). In flight, excluded by the brief: FLAKE-TIMING (test files only). Count: 12 + 3 + 4 + 6 + 12 + 3 = 40.

## 2. M05 Definition of Done
Ticked: name policy strict; deprecated aliases. Checked now on main 6e81ab76 (read-only): verify-repository-layout pass, verify-provenance pass, verify-name-policy --strict 0 errors, verify-own-code 0 hits. The area-12 UI comment (F1) is gone from main.
Open items and the smallest closers:
1. Audit areas map to own code or exclusions: M05-T09 (gap-list DEC-070 column plus the exclusion DEC; paper only).
2. Other-vendor own-code check at a frozen commit: M05-T03 re-run on a frozen post-integration commit, area 8 included, Codex (codex2 back 22 Nov) or Opus.
3. Layout, provenance, naming, own-code after the last M05 change: no change needed except to run the four gates once on the frozen commit; fold into M05-T10.
4. Legal and checksum lock: proposal exists (no locked file changes; one changelog line). M05-T10 applies the line after the re-run passes; G's yes is DEC-158.
M05-T04 shows `active` but its commits (375226f1, 6e67cae0) and the passing gates close it.

## 3. Done but still showing todo (or stale text)
- M03-T26 (todo): 461f9278, merged 2710423c.
- M06-T21 (todo): ce509f62, merged 957cd2e9.
- M08-T29: f5ebb657 / fe546692. M08-T30: 93e5a3d4 / 20425370. M08-T31: 0ff73aef / f664d9f6. M08-T32: 709d6b2a / ca4ebd22.
- M08-T35 18804e7b; T36 9890a187; T37 0129efa7 (leftover 2012bb8b); T38 21b66664 (c27d94a6); T39 49a05e07 (949d497f); T40 0651c338 (2e1f98a4); T41 9d93cc3b. All merge commits on main.
- M09-T22 (todo): a2fe2572, merged 435a63f4.
- M09-T13 (todo): merged 1db6497d (e20af84e).
- M09-T08, T09, T10, T18 ("done (branch, unmerged)"): on main via int/M09-fleet-base (e.g. 1a1a2eb0 for T09, dd74653c T10, 2a745183 T08/T11 tests).
- M09-T12 (accepted, "owed before main"): beb8144b and 0e98f050 are ancestors of main. M09-T19c (37ee797a), M09-T21 (69c83078), M09-T24 (merged with LAND-M09-T24 at 4173bbbd): all on main.
- M05-T04 (active): 375226f1, 6e67cae0.
