## RESULT INV-docs
status: done
summary: Documentation inventory complete. The umbrella docs and frozen-name wrapper behave as documented, and every link resolves in the live checkout. The main problem is governance: MASTER_PLAN.md contradicts itself on who leads Goal 2 (Codex lead on 7 Nov vs Claude manager), and no 8 Nov row records the pause commit a135127.
summary: clean-development doctor: all checks ok (runtime 0.6.6). The SessionStart hook's "lifecycle registration/cleanup failed" is not reproduced by doctor. Doctor warns about five unexpected dot-folders in ~ and ~/dev/.claude (outside this slice).
changes: none (notes written to /Users/owner/dev/source/teslatlas-service/.plan/work/INV-docs/notes.md)
verification: rg/ls/wc/git log/git ls-files and link-extraction loops (9 shell commands plus one notes write); `scripts/dev/run.sh teslatlas-compute true` and `teslatlas-edge` both exit 2 with the documented messages; `clean-development doctor` run; no build, test, network or write to the repo.
risks: MASTER_PLAN.md:21 and :339 still describe the Claude manager model that lines 16-18 supersede; the wrong model could be applied to Goal 2. The .plan/ scaffold sits in the umbrella repo against AGENTS.md's no-plan-files rule. BOOTSTRAP.md:19 would send a fresh-Mac setup down the wrong path for hub/CLAUDE.md.
questions_for_g: Which governance is live for Goal 2: the Codex lead (MASTER_PLAN.md:16-18) or the Claude manager (AGENTS.md, MASTER_PLAN.md:21 and :339)? Was the 8 Nov pause (a135127) intended, and should it get a dated row? Should .plan/ stay in the umbrella repo?
### Findings
1. exists
- Umbrella root: README.md (30 lines), CONTRIBUTING.md (17), SECURITY.md (7), AGENTS.md (127), CLAUDE.md (24), build-env.sh (140), .clean-development.json (schema 2).
- docs/development/: BOOTSTRAP.md (19), ENVIRONMENT.md (45), MASTER_PLAN.md (588), archive/ (about 350 files, dated sets 2026-08-11 to 2026-09-20), assessments/2026-09-25-code-review.md, decisions/2026-09-25-owner-qa.md. docs/licensing.md in live checkout.
- scripts/clone-children.sh; scripts/dev/: run.sh, run-worktree.sh, with-heavy-build-lock.sh, test-app-swift.sh, env.sh, storage.sh, supervise-command.py.
- .plan/ (tracked, 9 files, commit 8962c85): STATE.md (24 lines, unfilled template), master-plan.md (33), BACKLOG, DECISIONS, RETRO, CLEANUP, ARCHITECTURE, milestones/M00-foundation.md.
- Live checkout: app/ and hub/ product docs (hub/CLAUDE.md and hub/AGENTS.md tracked), public-docs/ (branch main), teslatlas-* product READMEs, sites/ (only .DS_Store), child-local-files, provenance-manifest.json, ideas/.
2. works
- `scripts/dev/run.sh teslatlas-compute true` and `teslatlas-edge true`: exit 2 with frozen/retired messages (ENVIRONMENT.md:13).
- Relative links in README.md, app/README.md, hub/.github/README.md (26 targets), public-docs/README.md all resolve in the live checkout (link loop with test -e).
- clone-children.sh names match BOOTSTRAP.md:9 (rg -o; script not executed).
- Helper wiring by rg: test-app-swift.sh calls supervise-command.py; run.sh, run-worktree.sh, build-env.sh use env.sh.
- Umbrella HEAD commits all dated 2026-11-08 (git log).
3. broken
- none in the live checkout. In the detached worktree, README.md links to product READMEs do not resolve (product checkouts are git-ignored and absent); environmental.
4. dead candidates
- scripts/dev/storage.sh: rg -l --fixed-strings "storage.sh" (excl. archive, .plan, .superpowers) finds only docs/development/assessments/2026-09-25-code-review.md. Callers outside the repo not checked.
- docs/development/assessments/2026-09-25-code-review.md and docs/development/decisions/2026-09-25-owner-qa.md: rg 'owner-qa|2026-09-25-code-review' finds no references.
- sites/ (live): only .DS_Store.
- .plan/ scaffold: STATE.md unfilled; no reference from MASTER_PLAN.md.
- docs/development/archive/: historical by design; not evaluated file by file.
5. contradictions
- MASTER_PLAN.md:3 says "Updated 2026-10-09" but holds 7 Nov rows (lines 16, 18, 461, 462).
- MASTER_PLAN.md:16-18 (Codex lead, gpt-6.1-sol) vs :21 (Claude manager Opus 5.5, Sonnet lanes; unmarked) vs :339 (Goal 2 coordinator is a Claude Code session; unmarked).
- AGENTS.md ("Roles and engines") and CLAUDE.md describe the Claude manager; AGENTS.md says MASTER_PLAN wins on model.
- a135127 "Pause Goal 2..." (8 Nov): no 8 Nov row in MASTER_PLAN; line 16 says development resumed 7 Nov.
- MASTER_PLAN.md:341 says the App path-depends on the frozen ../../teslatlas-compute; app/teslatlas-core/Cargo.toml:41-42 uses ../vendor/teslatlas-compute (vendored copy).
- clean-development version: 0.6.0 in ENVIRONMENT.md:13 and :25, scripts/dev/run.sh:48, scripts/dev/env.sh:4, MASTER_PLAN.md:428; 0.6.1 in AGENTS.md:111; runtime 0.6.6 per doctor.
- BOOTSTRAP.md:19 says hub/CLAUDE.md is untracked; git -C hub ls-files lists it and check-ignore finds no rule.
- Naming: MASTER_PLAN.md Tesatlas 10 lines vs Teslatlas 16; README.md keeps "Teslatlas workspace" title with "Tesatlas Apple app"; public-docs mostly Tesatlas, with one Teslatlas line each in README.md and AGENTS.md; rename completion not recorded in the parts read (MASTER_PLAN.md:428 schedules it after N1).
- teslatlas-sdk-swift/README.md, teslatlas-viewer/README.md, teslatlas-home-assistant/README.md state no retired/parked/frozen status; teslatlas-edge/README.md has one such line.
- hub/AGENTS.md:97 names gpt-6-luna and Fable; umbrella AGENTS.md names gpt-6.1-sol and gpt-6.1-terra only.
- AGENTS.md says no plan files in repositories; .plan/ is tracked in the umbrella.
6. open questions
- Live governance: handover under $TESLATLAS_LAB/v7/handover-archive/ (outside repo) and `git show a135127 --stat`.
- .plan/ intent: `git show 8962c85 --stat`.
- storage.sh external callers: `rg -l storage.sh ~/dev/machine`.
- sites/.DS_Store tracked: `git -C /Users/owner/dev/source/teslatlas-service ls-files sites`.
- Rename completion: rg 'Tesatlas|rename' in MASTER_PLAN.md after line 428.
- Neighbouring (out of slice): the dot-folder warnings from doctor and the hook's lifecycle failure need a machine-owner follow-up.
