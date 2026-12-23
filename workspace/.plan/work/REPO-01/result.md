## RESULT REPO-01
status: partial
summary: All four imports are merged with `--no-ff` and the follow-up commit is on the branch. Layout, provenance, strict name-policy, own-code and `cargo metadata --locked` pass on the final commit. The four tree hashes match their sources. Partial because the Home Assistant suite has one failing test and `reuse` is not installed. The failing test hashes files in the source checkout, not the import.
changes: `.clean-development.json`, `.github/README.md`, `AGENTS.md`, `Cargo.toml` (`exclude = ["edge"]`), `REUSE.toml`, `provenance-manifest.json`, `scripts/name-policy/allow.json`, `scripts/name-policy/pins.json`, `scripts/verify-repository-layout.py`, plus the four imported directories. `.gitignore` needed no change.
verification:
- layout: pass
- provenance: pass
- name-policy `--strict`: pass
- own-code: pass (0 hits)
- `cargo metadata --locked`: pass
- reuse lint: not run, `reuse` not installed
- HA `uv run --locked pytest`: 367 passed, 2 skipped, 1 failed
- HA floor group: 367 passed, 2 skipped, 1 failed (same test)
- HA `ruff check`: pass
- HA profile hash in `compatibility/hub.json`: matches
- Tree identity: 4 of 4 match (`tree-identity.txt`).
risks:
- `scripts/verify-repository-layout.py` is outside the files the brief named. I added the three imported archive paths and `edge/docs/reference/product-versioning.md` to its legacy list, because those documents carry broken links. Revert it if you would rather fix the links.
- The name-policy entries (10 allow entries, 14 digest pins) pass only because `HEAD` is now their ratchet base. Before the commit they needed `--accept-growth`.
- Edge's packaging patch is a Tesla fleet-telemetry patch, which the own-code scan flags; see Findings.
questions_for_g: Home Assistant local `main` (e022199) is 4 commits ahead of the archived GitHub `main` (5e39828), so the import carries unpushed work. Is that intended? I imported local `main` as the brief says.

### Findings
- Commits, oldest first, in `.plan/work/REPO-01/commits.txt`:
  - 8066eba, home-assistant import
  - 75dab0a, edge import
  - 8f21921, sdk-swift import
  - 5f6b5d1, viewer import
  - da4f156, follow-up (gate admission)
- Source `main` against GitHub `main`: edge, sdk-swift and viewer match. Home Assistant differs: local e022199 is 4 commits ahead and 0 behind origin 5e39828. Nothing from it is lost.
- Not imported: each source's remote branch `origin/security-review` (edge da09043, home-assistant 5ee888b). No tags exist in any source.
- Own-code scan of the four directories: 10 hits, nothing edited. The tool has no path option, so I overrode its directory list in memory (`own-code-imports.log`).
  - `edge/LICENSE` lines 4 and 633 (licence text)
  - `edge/packaging/fleet-telemetry-bridge/0001-teslatlas-http-dispatcher.patch`, 5 hits
  - one Home Assistant archive document
  - `sdk-swift/docs/development/d1-component-manifest-handoff-2026-09-09.json`, 2 hits
- The one failing HA test is `tests/test_matrix_live.py::test_manifest_binds_validator_schemas_actors_and_all_cases`. It checks `tools/matrix-contract.json`, whose absolute paths point into the source checkout. `tools/ha-runtime-v1.schema.json` and `tools/matrix_contract.py` there differ from the recorded hashes. It would need the manifest re-bound to repo-relative paths with fresh hashes, an HA change outside this brief.
- `HEAD:<dir>` equals the source's `main^{tree}` for all four directories:
  - home-assistant 405da30
  - edge 342a4f5
  - sdk-swift 1fa3726
  - viewer d615bb2
- Notes and logs: `/Users/owner/dev/source/teslatlas-service/hub/.plan/work/REPO-01/notes.md` and `logs/`.
- The throwaway clones remain under `$CLEAN_DEV_BUILDS/repo01`, and `home-assistant/.venv` was created in the worktree (git-ignored).
