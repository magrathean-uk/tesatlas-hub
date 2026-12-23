# M05-T02 notes

Hub read at fdf932b, committed tree only. Sheets in `$TESLATLAS_LAB/v7/independence/cleanroom/sheets/`; evidence in `evidence.md`; conventions every sheet follows in `sheet-conventions.md`. Areas 11 and 13 were drafted by in-session subagents (Sonnet) under the same conventions and checker, then reviewed and corrected here (private helper names removed from sheet 11; one list reworded in sheet 13 after its hub file list was widened).

## Where the hub contradicts or extends the gap list and check

Round-3 correction: the fix log and evidence are current; the drafting-history paragraph above describes round 1 only.

- (b) The gap list says no alias exists for the former verb or config table: true. It does not mention that the former schema-acknowledgement flag is already a hidden alias with a one-line deprecation warning (`cli.rs` 639 to 686). The former config table now fails with a hint (`ConfigError::UnknownTopLevelField`).
- (b) M05-T05's file list misses `scripts/name-policy/milestones.json`: the `deprecated-alias` class is not enabled, has no authority or `G2-9` review date, so its entries need that file changed and count as policy growth. DEC-032 now includes the milestones file and former-verb test in the implementation scope; the config and guide paths in sheet b must also follow.
- (b) Existing test `unknown_subcommand_names_source_check` asserts the former verb is refused; the alias requirement breaks that case, so M05-T05 must change the test.
- (d) The parity report (former-name serialised key) has no production caller at fdf932b, so no install holds a stored copy; the "persisted" label rests on the frozen class only. The fake vehicle API file is a whole-file owner-protected allow entry until G2-5. DEC-032 drops D6 entirely, leaving that file and entry unchanged.
- (e) No Rust code reads the macOS handover marker; recovery bundles carry key bytes, not file names (portable across a rename). `examples/interop_fixture.rs:198` also names the key file; not in the gap list.
- 11 The schema is a single floor at version 78 with no stepwise migrations; stores below the floor holding the former position literal are refused, not migrated, although code comments still speak of a migration step. The record-type constant lives in the mirror file and a store test (`c6_st_i28_schema_constants`) reads that file by path. The mirror now runs a store key check each loop and stops on a key that matches no stored import source. C11-interface paths, names and the summary signature (now seven arguments) are stale. All five C11-spec-review-r3 findings target the windowed redesign, not the current single-statement contract; the sheet records each as not applying, with the carry-over constraint if a rewrite adopts the redesign.
- 13 The dashboard-named column is `global_settings.grafana_url` (protocol SQL line 14, hub copy line 16, catalogue line 48). The hub SQL copy is not byte-identical to the protocol file: two extra leading comment lines (SPDX and a provenance line naming the owned protocol profile); statements identical. The real writer of the 1.4.0 pack is `src/import/source_db/physical_delta_pack.rs`, not in the gap list's paths.

## Recommended M05-T03 order

d, 11, b (via M05-T05), e, 13. Reasons in the sheets `INDEX.md`. Check each overlap before scheduling. Area 13 stays not ready under DEC-033 pending its table-text compatibility ruling; that deferral is the only unfinished handover boundary.
