## RESULT INV-layout
status: done
summary: Root layout, wrapper behaviour, build commands and clean-development config inventoried from the live checkout. Full evidence in `/Users/owner/dev/source/teslatlas-service/.plan/work/INV-layout/notes.md`.
- Five root entries are untracked and not ignored: `src/` (empty tree), `sites/`, `child-local-files/`, `.codex/` (all empty apart from `.DS_Store`), and `provenance-manifest.json` (an empty directory; the real file is `hub/provenance-manifest.json`).
- `scripts/dev/run.sh` rejection paths behave as documented (exit 2 for no args, frozen mirror and excluded viewer).
- clean-development doctor: all checks ok, but it does not confirm this repo is registered; the session hook reported a registration failure, so G should know.
changes: none (notes written to `.plan/work/INV-layout/notes.md` only)
verification: `ls -1A`, `git ls-files`, `git check-ignore -q`, `clean-development doctor` (pass, with warnings); `bash -n` on `scripts/clone-children.sh` and `scripts/dev/*.sh` (pass); `scripts/dev/run.sh` with no args, `teslatlas-compute`, `teslatlas-viewer` (exit 2, as documented); `rg -l -F` reference counts; `test -e` on clean-development buildDirs and depDirs (none present). No builds, tests or network calls.
risks: The "exists" and "dead" classifications for empty directories rest on find counts and rg, not on birth times. The doc-vs-memory conflict on the travel lab return is unresolved.
questions_for_g: Should the empty root entries (`src/`, `sites/`, `child-local-files/`, `.codex/`, `provenance-manifest.json/`) be removed? I have not touched them.

### Findings

1. exists
- Tracked umbrella: `docs/` (266 files), `ideas/` (46), `scripts/clone-children.sh`, `scripts/dev/{env.sh, run.sh, run-worktree.sh, storage.sh, supervise-command.py, test-app-swift.sh, with-heavy-build-lock.sh}`, `build-env.sh` (140 lines), `.clean-development.json` (schema v2), `README.md`, `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `SECURITY.md`, `.gitignore`.
- Tracked dot-folders: `.claude/` (3 hookify rules, `skills/`), `.grok/` (`lsp.json`, skills teslatlas-cargo, teslatlas-core-nav, teslatlas-ffi), `.impeccable/critique/` (dated 2026-09-20 evidence), `.superpowers/sdd/` (2026-09-10 plan), `.plan/` (not read).
- Ignored nested checkouts (README.md table): `app/` (has `teslatlas-core/`), `hub/` (Cargo workspace with `compute/`, `protocol/`, `sdk-typescript/`), `teslatlas-home-assistant/`, `public-docs/`, frozen mirrors `teslatlas-compute/`, `teslatlas-protocol/`, `teslatlas-sdk-typescript/`, retired `teslatlas-edge/`, `teslatlas-sdk-swift/`, excluded `teslatlas-viewer/`.
- Ignored: `.DS_Store`. `.git` is the git dir.
- Docs: `docs/development/ENVIRONMENT.md` (45 lines), `docs/development/MASTER_PLAN.md`.

2. works
- `scripts/dev/run.sh` with no args: usage, exit 2 (command run: `scripts/dev/run.sh`).
- `scripts/dev/run.sh teslatlas-compute true`: frozen-mirror message, exit 2.
- `scripts/dev/run.sh teslatlas-viewer true`: "Unknown or excluded product", exit 2.
- `bash -n` passes for `scripts/clone-children.sh` and all six `scripts/dev/*.sh` files.
- Ignore status matches README claims: `git check-ignore -q` marks `app`, `hub`, `public-docs` and all `teslatlas-*` mirrors as ignored.
- Product names in `scripts/dev/run.sh:15-23` match the four products in `docs/development/ENVIRONMENT.md`.
- `clean-development doctor`: storage external, runtime 0.6.6, hooks configured, 0 unfinished recovery transactions, 0 pending deletions.
- Documented commands, read but not run: `hub/AGENTS.md:39-40, :83`; `teslatlas-home-assistant/README.md:36`.

3. broken
- Empty or stray root entries, all untracked and not ignored, verified by find counts (0 files, or `.DS_Store` only): `src/` (empty tree `api/ application/ collection/ runtime/ storage/`), `sites/`, `child-local-files/`, `.codex/`.
- `provenance-manifest.json` at the umbrella root is a directory with 0 files (`wc -l` error: "Is a directory"). The live file is `hub/provenance-manifest.json`.
- Doctor warnings, neighbouring machine area, not investigated: seven unexpected dot-folders in `~` and `~/dev/.claude`; misplaced cache extras under the cache roots (`claude-tasks` 2.2 GB); literal cache paths in `<other-project>`, `<other-project>` and `:39`.
- No referenced file was found missing. `scripts/dev/run.sh` references product checkouts that exist.

4. dead candidates
- `src/`, `sites/`, `child-local-files/`, `.codex/`, `provenance-manifest.json/`: no tracked files; `rg -l -F child-local-files` returns 0 files.
- `.impeccable`: `rg -l -F .impeccable` returns 0 files (contents are dated evidence).
- Root `.clean-development.json` declares `teslatlas-viewer/dist`, `teslatlas-viewer/node_modules` (viewer excluded), and `teslatlas-protocol/.venv`, `teslatlas-sdk-typescript/{dist,node_modules}` (frozen mirrors). These are inferred stale declarations.
- No TODO, FIXME or XXX in `scripts/` (`rg`).

5. contradictions
- `docs/development/ENVIRONMENT.md`, "Product commands" paragraph: calls clean-development 0.6.0 a compatibility shim; doctor reports runtime 0.6.6 (inferred stale doc).
- `docs/development/ENVIRONMENT.md`, "Lab and VMs" paragraph, and `docs/development/MASTER_PLAN.md` rows at lines 425, 428 and 457: say the travel lab is internal until <date>, `return.sh` copies it back on <date> and re-enables `dev-update`. The owner's memory (outside repo) says the lab returned on <date> and `return.sh` is retired. Doc and memory disagree.
- `ENVIRONMENT.md` says keep 30 GiB free; global AGENTS sets 40 GB internal minimum (different scopes, inferred).

6. open questions
- Is this checkout registered with clean-development? Doctor is global and silent. The hook said registration and cleanup failed. Settle: the tool's project-status subcommand (`clean-development --help`, not run).
- Who created the empty root entries, and when? Settle: `stat -f '%SB' <path>` for each.
- Which file references `sites/` (1 file per rg)? Settle: `rg -n -F 'sites/' --glob '!.plan/**' .`
- Does `~/dev/machine/storage.conf` still point `LAB_ROOT` at the internal travel copy? Settle: `rg -n LAB_ROOT ~/dev/machine/storage.conf`.
- Build and test commands for hub-protocol, hub-sdk-typescript and App, and `build-env.sh` lines 41-140, were not read or run. Settle: read `hub/protocol/AGENTS.md`, `hub/sdk-typescript/AGENTS.md`, `app/AGENTS.md`.
- `scripts/dev/supervise-command.py` and `storage.sh` behaviour not read. Settle: `python3 -I -m py_compile` and reading the header.
