## RESULT M03-T27d
status: partial
summary: done-unverified (no slot). hub@6a4b1e4c: every import commit now keeps or supersedes each active repair, through one hook in `consume_import_generation_with_history_in` that runs before the generation is consumed.
Keep: the repaired row is written back where the import overwrote it, `L` is untouched, and no head is added. Supersede: the rows are restored with journal entries and `L` is rewritten, all in the commit transaction.
The run's candidate capture is staged for its commit (`stage_import_drive_repair_capture`) from `import_pass` and from staged history; an aborted run's capture is dropped.
The 5 new `broken_drive_repair_import_` tests pass (unchanged direct and staged re-imports, closed fragment, deleted destination, #60 crash and resume, source digests after apply and undo).
Notes, the commit paths covered and what T27e needs: .plan/work/M03-T27d/notes.md.
changes: src/storage/db/drive_repair.rs, src/storage/db/import_finalization/base_publication.rs, src/storage/db/import_publication.rs, src/import/source_db/importer.rs, src/import/source_db/importer/broken_drive_repair_import_tests.rs (new; declared in importer.rs)
verification: cargo check --locked --all-targets pass (check-2); cargo test --locked --lib -- broken_drive_repair_import_ 5 passed, 0 failed (check-3); the four repository gates pass. Not run (no slot within the 1800 s cap, load 99): the regression filters (broken_drive_repair_, import_seam, handback, seam_physical_route_, design_later_60_, kept_archive and the four publication_tests names) and cargo clippy --locked --all-targets -- -D warnings; the command is in /Volumes/4TB/dev/jobs/teslatlas-service/M03-T27d-check-4/cmd.txt
risks: clippy and the wider regression filters have not run on 6a4b1e4c. The new test module is declared in importer.rs, which is now at 2999 of the 3000-line cap. A kept repair writes a journal entry only when the import itself journalled its source copy, which assumes the client takes the last mutation for a row as final.
questions_for_g: none
