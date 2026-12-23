## RESULT INV-dead
status: done
summary: Slice inventoried read-only. Retired teslatlas-edge, teslatlas-sdk-swift and excluded teslatlas-viewer are still on disk and referenced by live scripts/docs. Frozen mirrors are not Cargo-consumed by hub or app, and they differ from hub/ (9, 85, 147 entries). sites/ and child-local-files/ are empty. Full evidence in .plan/work/INV-dead/notes.md (48 lines).
changes: .plan/work/INV-dead/notes.md (created; no repository files touched)
verification: clean-development doctor (pass; WARN only for dot-folders outside slice); cargo metadata --locked --no-deps in hub/ and teslatlas-compute/ (both exit 0); git log -1 per nested repo (pass); diff -rq mirror vs hub (run, counts recorded); git cat-file -t for MASTER_PLAN hashes (all commits); rg reference sweeps (run, counts recorded)
risks: Mirror divergence is counted by file list, not per-file content; GitHub archive state of mirrors and viewer is unchecked (no network); src/ contents not inspected.
questions_for_g: Is teslatlas-viewer meant to be deleted now? MASTER_PLAN.md:392 says the local checkout is removed after the push, but it is still on disk. Should the three mirrors be archived now, or kept until the App re-pins Compute (README.md:13)?
### Findings
1. exists
- scripts/ tracked, 8 files; last commit 0268018, 2026-11-07 (git ls-files, git log -1).
- ideas/ tracked, 46 files (13 top-level .md, requests/ 32); last commit 215f090, 2026-10-18.
- Ignored but present: teslatlas-edge, teslatlas-sdk-swift, teslatlas-viewer, teslatlas-compute, teslatlas-protocol, teslatlas-sdk-typescript, teslatlas-home-assistant, sites/, child-local-files/, src/, hub/, app/ (git status --ignored; .gitignore:2, :4, :8 for app, hub, compute).
- Nested HEADs (git -C <dir> log -1): edge fcfe98f, sdk-swift 14b26e4, viewer 4fe7019, compute 41eba50, protocol 306116c, sdk-typescript 3255225, all 2026-10-20; hub 734fc0a 2026-10-27; app 401b79c7 2026-10-22.
- hub Cargo workspace members = ["compute"] (hub/Cargo.toml:13-14); compute path dep at hub/Cargo.toml:34; lib hub/src/lib.rs; bin hub/src/application/main.rs:22.
- Umbrella src/ (private): api, application, collection, runtime, storage (ls).
2. works
- clean-development doctor: all checks ok, including runtime, hooks and leases. Hook dispatch and completion reported "not tested" by the doctor.
- cargo metadata --locked --no-deps: exit 0 in hub/ and teslatlas-compute/ (manifests and lock consistent; not a build).
- MASTER_PLAN.md:341 commits exist: edge 9aa14d9 and f2498ea, sdk-swift eee7e1d, home-assistant fd45cf1, hub 3ec7691 (git cat-file -t).
- Mirror vs hub tree (diff -rq, excluding .git and build dirs): compute 9 entries, protocol 85, sdk-typescript 147. Mirror-only tooling plus hub-only conformance files. Divergence inferred from lists.
3. broken
- none found by the commands run
- stale: scripts/clone-children.sh:16-22 still lists the retired and mirror repos as clone targets (not executed)
4. dead candidates
- teslatlas-edge (retired): 83 files reference it; live hits README.md:16, AGENTS.md:22, scripts/clone-children.sh:18, scripts/dev/run.sh:22 (rejects it). No hub or app path dependency.
- teslatlas-sdk-swift (retired): 84 files; live hits AGENTS.md, README.md, scripts/clone-children.sh:19, scripts/dev/run.sh:22. No code import found.
- teslatlas-viewer (excluded): 37 files; live hits AGENTS.md:23, README.md:17, scripts/clone-children.sh:22, MASTER_PLAN.md:391-392. No import found.
- Mirrors compute/protocol/sdk-typescript: 7, 87, 80 referencing files. hub uses hub/compute (hub/Cargo.toml:34); app uses a vendored copy (app/teslatlas-core/Cargo.toml:42). Not consumed by Cargo path from the umbrella.
- sites/ and child-local-files/: empty apart from .DS_Store; child-local-files has 0 references; sites has 1 archive-only reference.
- Umbrella src/: no name reference in README, AGENTS or scripts (inferred unused; contents not inspected).
- ideas/ superseded headers: PLAN.md:3, MULTI_AGENT_DEVELOPMENT.md:3, M9_CONTROLLER_RELEASE_PROOF.md:3, GOAL.md:3 and :9.
- Hub modules: no zero-reference module; lowest are auth (2) and storage (3) hits.
- Abandoned TODO/FIXME in ideas/ and scripts/ (excluding archive): none.
5. contradictions
- MASTER_PLAN.md:392 says the viewer local checkout is removed after the push; teslatlas-viewer/ still exists at 4fe7019.
- MASTER_PLAN.md:391 (excluded) and :392 (scrapped, archived) both describe viewer; AGENTS.md:23 and README.md:17 say excluded, source preserved.
- MASTER_PLAN.md:386 says the Cargo workspace holds protocol/ and sdk-typescript/; hub/Cargo.toml:13-14 lists only compute (protocol and sdk-typescript are not Cargo members; inferred from pyproject.toml and package.json).
- README.md:13 keeps the mirrors until the owner requests archiving; MASTER_PLAN.md:392 says the three merged repos were archived in the same push batch. GitHub state unchecked.
6. open questions
- Per-file mirror divergence: git -C hub diff 3e02e8f^ 3e02e8f -- compute protocol sdk-typescript.
- Callers of scripts/clone-children.sh: rg -n clone-children excluding archive, plus any launch config outside the repo.
- src/ contents and ignore rule: ls -la src/*; git check-ignore -v src.
- app/ and teslatlas-home-assistant/ dependencies on mirrors: rg in *.toml, *.json, *.pbxproj.
- GitHub archive state: gh repo view magrathean-uk/<repo> --json isArchived (network, outside this slice).
- Neighbour (one line): doctor WARNs for dot-folders ~/.asc, ~/.agent-reach, ~/.asc-web-session-locks, ~/.claude-science, ~/.grokbot and ~/dev/.claude. The SessionStart notice said clean-development lifecycle registration or cleanup failed; the doctor does not show that as a failure.
