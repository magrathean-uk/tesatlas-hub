## RESULT ASSESS-hub-v2
status: done
summary: Merged 15 slice results into one hub assessment, with an ownership map of 16 non-overlapping rows.
summary: I spot-checked 17 of about 110 claims (about 15 percent) and applied all 5 corrections in the body.
summary: Hub is at 734fc0a. Goal 2 is paused (M2P-250), and no product source has been integrated.
changes: `/Users/owner/dev/source/teslatlas-service/.plan/work/assessment-hub.md` (new). `.plan/work/ASSESS-hub-v2/` was not written to.
verification: `wc -l assessment-hub.md` gave 139 (pass, under 150). A section-heading grep shows all nine in order (pass). I ran rg, sed, shasum, `diff -rq` and `git status --ignored` for the spot-checks. I ran no builds or tests.
risks: Hub build and test health is unmeasured; no slice ran cargo.
risks: The Home Assistant client pins retired hub-http-v1@1.0.0 (`teslatlas-home-assistant/custom_components/teslatlas_hub/current_hub_client.py:48`). Breakage against the current Hub is likely but untested.
risks: Token revoke exposure has no confirmed guard. The legacy collector is the default, and I found no runtime check that TeslaMate is stopped.
questions_for_g: Which governance is live for Goal 2, the Codex lead (`MASTER_PLAN.md:16-18`) or the Claude manager (`MASTER_PLAN.md:21`, `AGENTS.md`)?
questions_for_g: Has the 12 October first managed refresh run, and where does the Hub run today? Neither is recorded.

### Findings
1. Refresh ownership is contradictory. `MASTER_PLAN.md:372` and `:468` say TeslaMate stays sole owner, while `hub/docs/architecture/security-model.md:19` and `hub/src/auth/credentials.rs:3` say the Hub owns it. The legacy collector is the default (`hub/src/runtime/config.rs:645-648`, `:1085-1091`). The only guards found are Hub-internal (flock, collector lease) and the migration handover gate (`hub/src/import/source_db/importer.rs:1075`). Keep TeslaMate as sole refresh owner until a dated handover row exists.
2. The served profiles are hub-http-v1 1.3.0 and hub-sync-v1 1.3.0, with a 1.4.0 selector also accepted (`hub/src/api/server.rs:101,106`; `hub/src/api/server/hub_sync_v1.rs:12`). All three hub-sync profiles are marked "candidate" in `profile.json`, and 1.5.0 is declared but not served. HA is on the retired 1.0.0, and its compat hash does not match the bundled `profile.json` (`teslatlas-home-assistant/compatibility/hub.json:5`).
3. Storage is one SQLite schema floor at version 78, with no migration chain (`hub/src/storage/db.rs:63`). PostgreSQL is a read-only import source only. The Cargo workspace holds only `compute` (`hub/Cargo.toml:13-14`).
4. Nothing from Goal 2 is integrated: parts E, K, S, M are accepted only in the lab candidate, V1 is blocked, and no work resumes until the owner says so (`MASTER_PLAN.md:466`). The frozen mirrors have drifted from hub, and the viewer, edge and sdk-swift checkouts are still on disk.
5. The plan docs are stale. `MASTER_PLAN.md:3` says "Updated 2026-10-09" but holds rows to 8 Nov, status cells cite five different hub shas, and `~/Desktop/TESLATLAS-DEV.md` is missing. Plan against `hub/` HEAD 734fc0a, not the status cells.

- **Corrections applied: 5.**
  - The `discovery.rs:24` line is a doc comment; the real pins are in `server.rs:101,106`.
  - `hub/.ruff_cache` is git-ignored, not untracked.
  - `hub/docs/development/PLAN.md` exists.
  - The "no guard" claim became partial, because the migration handover gate exists.
  - Mirror diff counts are unstable by method (protocol 123 vs 85, compute 10 vs 9, sdk-typescript 148 vs 147), so I kept only the fact of drift.
- **Open questions** (full list in the file; each slice's `notes.md` has its own):
  - Did the 12 October managed refresh run, and where does the Hub run today?
  - Are V1 and the QD jobs actually stopped after M2P-250?
  - Does the HA handshake accept 1.3.0?
  - Is `teslatlas-protocol/compatibility/` meant to exist?
  - What is the live governance model?
  - Where is the missing passover?
