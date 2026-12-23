## RESULT REV-CX-M06-T18
status: done
summary: verdict: changes-required
reviewed: 7549ebf
changes: none
verification: Frozen diff and call paths inspected; `git diff --check 957a30c..7549ebf` passed. No builds or tests run.
risks: Read-only sandbox prevented saving progress and evidence files.
questions_for_g: none
### Findings
1. P1 - `src/storage/data_recovery.rs:2463`: The name-only skip accepts directories and symlinks as Finder metadata. Adding a directory `.DS_Store` containing arbitrary files, or a symlink `._x`, to an otherwise valid backup root now passes verify and restore validation. Fix: inspect each candidate with non-following metadata and ignore only regular files; reject directories, symlinks and other file types.
2. P2 - `src/storage/data_recovery.rs:2382`, `src/storage/data_recovery/streamed_directory.rs:141`, `src/storage/data_recovery/streamed_directory.rs:204`, `src/storage/data_recovery.rs:1752`: Other walkers still reject ordinary Finder files. A valid schema-2.2 backup with `.DS_Store` in `data/packs/noop` fails with “unknown member”; a streamed directory backup with it in `data/packs/sha256` fails with “unexpected pack member”. The streamed copy and restored-pack checks also lack the filter. Fix: consistently skip regular Finder metadata files in these walkers before filename validation, counting and copying, while retaining required-member and digest checks.
