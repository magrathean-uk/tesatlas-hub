# Brief INV-M08-T17-PACKBYTES - what the SQLite update changes in pack bytes, and what that costs an installed Hub

## Context
- Hub repository `/Users/owner/dev/source/teslatlas-service/hub`. Two frozen commits: main `7a6e17b5` (old versions) and `83e6c959` (branch `task/M08-T17-dependency-advisories`: rusqlite 0.41.0 with the bundled SQLite 3.54.0, the zstd crates and others, for six advisories that `scripts/audit-dependencies.sh` names on main). Read with `git show`, `git diff` and `git grep`; do not check out or switch branches. The vendored or registry sources of rusqlite and libsqlite3-sys may be read where they are on disk if you need them.
- On the night of 17 November a whole-suite run on a candidate that held `83e6c959` failed `sync::hub_pack::tests::delta_v2_fixtures_regenerate_deterministically_and_validate_lineage` (`src/sync/hub_pack/tests/deltas.rs:669`, NotFound: a regenerated pack is not found under its recorded digest). The same test passes on main and on a candidate without the update. Its log: `/Volumes/4TB/dev/jobs/teslatlas-service/night-20261117/out/alone-sync__hub_pack__tests__delta_v2_fixtures_regenerate_deterministically_and_validate_lineage.log`.
- The lead's guess, to confirm or refute: a pack is a compressed SQLite file; the SQLite file header records the library version that last wrote it; so the same rows give other bytes and another digest under the new library.
- The owner's installed Hub holds about 2,660 packs (19 GB) written by the old library, and a paired phone that has downloaded them. The update has to land before the first install of the renamed build, or be shown safe to land after it.
- The writer's notes of the update: `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T17/output.md` and `round2.md`.

## Task
Answer each question with file and line, and say for each statement whether you read it or infer it.
1. Which bytes of a pack depend on the SQLite library's version or build: header fields, page layout, free pages, default settings that changed between the two versions, anything else? Is the guess right, and is it the whole difference? Name every place where the Hub produces pack bytes (first head, rotation's full replacement, delta packs, context copies, import and repair paths) and say for each whether its bytes change.
2. Where does the Hub rely on producing the same bytes again: reuse of digest-identical objects, comparison of a regenerated pack with a recorded digest, recovery after an interrupted publication, the hand-back's unchanged answer, fixtures? For each: what happens on an installed Hub at the first start and at the first publications after the update, with a store written by the old library? In particular: does any publication after the update emit history packs again under new digests, how many of the 2,660, and what does a paired phone then download again?
3. Is anything refused or broken, and not merely repeated: a recovery path that expects an old digest, a verification that fails, a head that cannot be rebuilt, a backup or restore that compares bytes?
4. What do the phone-side readers in this repository's protocol and TypeScript SDK verify: only the digest of bytes they download, or also bytes they produce themselves?
5. Options, each with cost and risk, then your recommendation: (a) accept new digests for packs written from now on and regenerate the fixtures; (b) make pack bytes independent of the library version (say exactly which header fields would be fixed, whether SQLite reads such a file without complaint, and what it means for packs already written); (c) another route you see. Say which option changes the pack format or needs a migration, and which is safe to land before the first install on the owner's Mac.
6. The Clippy error of the same update (`src/storage/db/tests/b3_c9_cc.rs:215`, a useless conversion): the fix in one line.

Write `/Users/owner/dev/source/teslatlas-service/.plan/work/INV-M08-T17-PACKBYTES/findings.md`, at most 120 lines: the six answers in this order, then one paragraph of recommendation.

## Constraints
- Read-only except that folder. No builds, tests, git writes or network. No Keychain access of any kind (never run `security`).
- Own code: TeslaMate's source is not opened.
- Public text in the repository calls TeslaMate "the source application"; your findings file is private and may name it.

## Done when
- The summary starts with `verdict: (a)`, `verdict: (b)` or `verdict: (c)`, then `read: 7a6e17b5 83e6c959`.
