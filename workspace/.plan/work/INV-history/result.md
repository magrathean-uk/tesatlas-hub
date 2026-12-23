## RESULT INV-history
status: done
summary: The plan of record is docs/development/MASTER_PLAN.md (Goal 1 App 6.5; Goal 2 Hub/App v7, paused by the 8 Nov 2026 wind-down row at :466). Umbrella history, tags, product HEADs and cited SHAs were confirmed.
summary: AGENTS.md:10 cites ~/Desktop/TESLATLAS-DEV.md, which is missing. The most likely location is ~/dev/machine/records/teslatlas/desktop-passover.before-20261106.md (inferred from the file name).
summary: clean-development doctor ran as the SessionStart hook asked: storage and hooks OK, with warnings. It does not reproduce the hook's "lifecycle registration/cleanup failed" message, so project ownership registration is unverified; G should check.
summary: Full detail is in .plan/work/INV-history/notes.md (66 lines).
changes: .plan/work/INV-history/notes.md (new; the only file written)
verification:
- git log --oneline -20, git tag -l, git -C <product> log --oneline -20 and tag -l: pass
- git cat-file -t on 10 cited SHAs (hub, app, umbrella dba3dac): pass, all exist
- git show a135127 -- docs/development/MASTER_PLAN.md: pass
- ls, wc, git ls-files, git remote -v, git check-ignore -v: pass
- clean-development doctor: ran, exit code not captured (pipeline printed blank); warnings recorded
- Read and Grep on MASTER_PLAN.md, lab archive, REVIEW.md, ideas/README.md and records: pass
- Not run: network (gh), hub test-provenance gate, $TESLATLAS_LAB/v7 receipts
risks:
- A session started from the missing or stale passover may follow the wrong role model (Opus manager vs Codex Sol lead).
- Most plan status cells are stale under the plan's own rule (:27), so Goal 1 and Goal 2 status reads as current when it is not.
- src/, sites/ and child-local-files/ are present, untracked and not ignored; they could be committed or lost by mistake.
questions_for_g:
- Which role model is authoritative for the next session: the Opus manager with Sonnet lanes (AGENTS.md "Roles and engines"; MASTER_PLAN.md:21) or the Codex Sol lead (MASTER_PLAN.md:16-18; the 7 Nov starter)?
- Should teslatlas-viewer/ stay on disk until the archive push is confirmed (plan :392)?
### Findings
1. exists
- docs/development/MASTER_PLAN.md:1-588 is the only plan. Goals :5-12; Goal 1 milestones :144-155; Goal 2 Decisions :343-435; Authorisations :436-467; Work table :498-510; Milestones :573-581.
- Umbrella root: AGENTS.md (passover cited at :10), CLAUDE.md, CONTRIBUTING.md, README.md, SECURITY.md, build-env.sh, .clean-development.json, .gitignore.
- Tracked: docs/ (266 files), ideas/ (46), .plan/ (10), scripts/ (8, incl. scripts/dev/ and clone-children.sh), dot-dirs .claude .grok .impeccable .superpowers.
- docs/development/archive/ (20 entries, 2026-08-11 to 2026-09-30); ENVIRONMENT.md; BOOTSTRAP.md.
- ideas/README.md (archive index), ideas/PLAN.md (app-only plan), ideas/requests/ (32 dirs).
- Product checkouts, untracked by the umbrella: app 401b79c7; hub 734fc0a; teslatlas-home-assistant 5e39828; teslatlas-compute 41eba50; teslatlas-protocol 306116c; teslatlas-sdk-typescript 3255225; teslatlas-edge fcfe98f; teslatlas-sdk-swift 14b26e4; teslatlas-viewer 4fe7019.
- Lab: /Volumes/4TB/dev/lab/teslatlas-v7/plan-archive/MASTER_PLAN-20261007-before-rewrite.md (only file); plan-review-20261007/REVIEW.md and findings.txt.
- Records: ~/dev/machine/records/teslatlas/ (PASSOVER.md, PASSOVER.md.pre-20261107, desktop-passover.before-20261106.md); records/teslatlas-service/ (development-20261107, planning-20261107).
- ~/Desktop/START-TESATLAS-SERVICE.md (7 Nov starter; header only read).
2. works
- Umbrella: git log --oneline -20 (head 8962c85; a135127 second). git tag -l returns none.
- Tags: app 22 (git -C app tag -l | wc -l); hub 4 (v1.0.0, v1.0.0-alpha.1, v1.0.0-beta.1, v2026.36.1); all other products 0.
- Cited SHAs exist (git cat-file -t): hub 215b56b, f269f66, e3e1b75, e73ce37, 734fc0a; app 00bd28b8, 1f2d2e22, 515645e3, af97102f; umbrella dba3dac (previous plan).
- a135127 (path-limited git show): adds the wind-down row at MASTER_PLAN.md:466 and rewrites the G2-4 status cell at :504. The S3 milestone at :580 is unchanged.
- Lab archive has 16 headings; REVIEW.md has sections 1-6 (Grep).
- origin is github.com/magrathean-uk/teslatlas-workspace (git remote -v), matching AGENTS.md.
- clean-development doctor: storage external (4TB mounted); runtime 0.6.6; Claude and Codex hooks configured (dispatch not tested); 22 active leases; 0 pending deletion manifests. Warnings: 7 unexpected dot-folders in ~ and ~/dev; 15 unmanaged cache extras (claude-tasks 2.2 GB); 3 literal cache paths in <unrelated-private-project> LaunchAgents (neighbouring area). No lifecycle-registration failure reproduced.
3. broken
- ~/Desktop/TESLATLAS-DEV.md is missing (Glob under ~/Desktop: no results). ~/Desktop/teslatlas.md (2 Nov passover, per memory) is also missing.
- Probable location: records/teslatlas/desktop-passover.before-20261106.md (203 lines, "Written 5 November 2026"). It still cites ~/Desktop/TESLATLAS-DEV.md at :142, :147 and :168. Inferred; not confirmed.
- MASTER_PLAN.md:3 says "Updated 2026-10-09" but rows run to 2026-11-08 (:466-467).
- Not checked: $TESLATLAS_LAB/v7 receipts cited by the plan; hub scripts/test-provenance.sh (the G2-2 cell records three files lacking SPDX lines).
4. dead candidates
- docs/development/archive/: 20 entries; includes STATUS.json and TASKS.json copies under 2026-09-20 and 2026-09-21 review directories. The live-reference Grep was capped at 30 files, so "unreferenced" is not settled.
- ideas/ (14 md, requests/ 32 dirs): README.md:3-5 marks them historical since 2026-08-14. ideas/PLAN.md is an app-only plan. Reference Grep capped; not settled.
- docs/development/.DS_Store (10 KB, 8 Oct): untracked (git ls-files returns 0).
- src/, sites/, child-local-files/ (one file each): untracked and not ignored (git check-ignore matched only public-docs/, via .gitignore:3).
- Grep for TODO, FIXME, XXX, abandoned and deprecated in scripts/: no matches.
5. contradictions
- Roles: MASTER_PLAN.md:21 (Opus manager, five Sonnet lanes) vs :16-18 (Codex sol lead, M2P-209/213) vs AGENTS.md "Roles and engines" (Opus manager) vs START-TESATLAS-SERVICE.md (Codex Sol lead). The plan says it wins on process but does not list the superseded lines.
- S3 milestone (MASTER_PLAN.md:580) says "resumed the same evening"; the 8 Nov pause at :466 is not reflected there.
- Status cells: only G2-2 and G2-4 cite current hub HEAD 734fc0a; Goal 1 cells cite app SHAs other than HEAD 401b79c7; the rule at :27 makes these stale.
- Viewer: :392 says the local checkout is removed after the archive push; teslatlas-viewer/ still exists (4fe7019). No push evidence in this slice.
- Edge: plan says archived (AGENTS.md; :362); teslatlas-edge/ is still a checkout with later commits, and the G2-2 cell does not list Edge archival.
- Umbrella scope: AGENTS.md says the root tracks guidance, docs/, scripts/ and ideas/; git also tracks .plan/, the dot-dirs and root files.
- Passover: AGENTS.md:10 and the records file both point at the missing Desktop file.
- ideas/PLAN.md (app-only; hub boundary) predates the Hub decisions at MASTER_PLAN.md:349-399; README marks it historical.
6. open questions
- Where is the Desktop passover now? Check ~/.Trash and /Volumes/4TB/.Trashes/501 for TESLATLAS-DEV*; diff any copy against records/teslatlas/desktop-passover.before-20261106.md.
- Which role model is authoritative? Needs an owner-recorded row in MASTER_PLAN.md (:461-467) or an AGENTS.md update.
- Did the viewer archive push happen? gh repo view magrathean-uk/teslatlas-viewer --json isArchived (network; not run).
- Are src/, sites/ and child-local-files/ meant to be untracked? git status --porcelain --ignored would settle it (not run).
- Do the $TESLATLAS_LAB/v7 receipts exist? ls /Volumes/4TB/dev/lab/teslatlas-v7/v7/ (not run).
- Does the lifecycle-registration failure exist? Rerun clean-development doctor and check its registration log.
- Neighbouring area: omitted.
