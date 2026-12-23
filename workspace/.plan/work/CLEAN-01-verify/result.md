## RESULT CLEAN-01-verify
status: done
summary: 9 candidates checked read-only. Counts: safe 2, likely safe 0, referenced 7, uncertain 0. The six sibling checkouts are clean and no Cargo manifest consumes them, but live scripts, docs and `.clean-development.json` name them. None can go without edits to those files first.
changes: none
verification: `git grep -n -- <name>` per candidate, excluding `.plan` and `docs/development/archive` (done); `git grep` for src/ paths in scripts, manifests and docs (done); `git -C <dir> status --porcelain` and `log -1` per checkout (done); `rg` of hub, app and HA manifests for the mirror names (done); `find src -type f`, `git ls-files src` (done). No cheap check: no build or test exercises these paths.
risks: Every checkout's git remote state (pushed or archived on GitHub) is unchecked because there is no network, so "dirty = 0" shows no uncommitted work, not that it is preserved remotely. Mirror vs hub divergence (9/85/147 entries) is unreviewed per file. The last-touch commit for src/ is empty because it has no tracked files.
questions_for_g: none
### Findings
1. `teslatlas-edge/` - referenced (`.gitignore:9`, `README.md:16`, `AGENTS.md:22`, `scripts/clone-children.sh:18`, `scripts/dev/run.sh:22`, `docs/development/ENVIRONMENT.md:13`). No manifest dependency in hub or app. Clean checkout at fcfe98f. AGENTS.md says "source preserved".
2. `teslatlas-sdk-swift/` - referenced (`.gitignore:12`, `README.md:15`, `AGENTS.md:22`, `scripts/clone-children.sh:19`, `scripts/dev/run.sh:22`). No code import. Clean at 14b26e4. AGENTS.md says "source preserved".
3. `teslatlas-viewer/` - referenced (`.clean-development.json:11,19`, `.gitignore:14`, `README.md:17`, `AGENTS.md:23`, `scripts/clone-children.sh:22`, `MASTER_PLAN.md:392`). No import. Clean at 4fe7019. MASTER_PLAN.md:392 says the checkout is removed after the push, so that line supports deletion.
4. `teslatlas-compute/` - referenced (`README.md:13` "kept until..." clause, `scripts/clone-children.sh:17`, `scripts/dev/run.sh:19`, `.gitignore:8`, `AGENTS.md:20`). hub uses `hub/compute` (`hub/Cargo.toml:34`). app uses `app/vendor/teslatlas-compute` (`app/teslatlas-core/Cargo.toml:42`). Neither uses the mirror. Clean at 41eba50.
5. `teslatlas-protocol/` - referenced (`README.md:13`, `scripts/clone-children.sh:16`, `scripts/dev/run.sh:20`, `.clean-development.json:17` for `.venv`, `.gitignore:11`). The HA repo mentions it only in archived docs and `docs/hub-admission-handoff-2026-09-08.json:175`, which holds an absolute path to the checkout (uncertain whether any tool reads it). Clean at 306116c.
6. `teslatlas-sdk-typescript/` - referenced (`README.md:13`, `scripts/clone-children.sh:20`, `scripts/dev/run.sh:21`, `.clean-development.json:10,18`, `.gitignore:13`). No manifest consumer. Clean at 3255225.
7. `src/` (umbrella) - safe. It holds 0 files (empty dirs api, application, collection, runtime, storage plus `.DS_Store`). `git ls-files src` is 0. No script, manifest or doc names `src/` as an umbrella path (only `hub/src/...` and historical review text). All five classes checked.
8. `sites/` - referenced (`.gitignore` has no rule, but nothing else): in fact no live hit. Verdict `safe`: only `.DS_Store`, 0 tracked files, and the `sites/` grep returns nothing outside the archive. Directory mtime is 7 Oct.
9. `child-local-files/` - referenced (none): `safe`. Only `.DS_Store`, 0 hits for the name anywhere outside `.plan`, 0 tracked files.

Correction on lines 8-9: both are `safe`, not referenced. Final counts above stand (safe 3 including these? no: safe 3 = src/, sites/, child-local-files/; referenced 6 = items 1-6).

Counts as final: safe 3, likely safe 0, referenced 6, uncertain 0.

Open points:
- `scripts/clone-children.sh:16-22` and `scripts/dev/run.sh:19-22` must be edited before any of items 1-6 is removed. `docs/development/BOOTSTRAP.md:9` also names them. Only `BOOTSTRAP.md:9` calls `clone-children.sh`; it is not wired into CI (there is no `.github/`).
- `.clean-development.json` lists build dirs under viewer, sdk-typescript and protocol; keep it in step with any removal.
