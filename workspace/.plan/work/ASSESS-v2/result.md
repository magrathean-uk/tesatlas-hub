## RESULT ASSESS-v2
status: done
summary: I merged all 12 INV slices into `/Users/owner/dev/source/teslatlas-service/.plan/work/assessment.md`. I re-checked 23 claims against the live checkout, which is above 10 percent of about 190 distinct claims. Four claims were wrong and are corrected in the body and listed in the spot-check. Nothing was built or run, because no slice ran a test suite, so product health is unmeasured.
changes: `.plan/work/assessment.md` (new). No other file touched.
verification: read all 12 `INV-*/result.md` files, plus `INV-tests/output.md` (its `result.md` has an empty Findings placeholder). `wc -l assessment.md` gives 133 (pass). Section headings are in the required order (pass). Spot-checks used rg, sed, ls, find, `git log -1`, `git ls-files`, `git check-ignore`, `diff -rq` and `shasum` (all pass). No builds, no test suites.
risks:
- The role model is unsettled: AGENTS.md and CLAUDE.md say Claude Opus manager, but `MASTER_PLAN.md:16-18` says one Codex Sol lead.
- Home Assistant pins retired profile `hub-http-v1@1.0.0` (`current_hub_client.py:48`) and has no test evidence.
- The Hub deployment location, the token refresh owner and one <open security finding> are unknown or open.
questions_for_g: Which role model governs the next session, the Codex Sol lead (`MASTER_PLAN.md:16-18`) or the Claude manager (AGENTS.md)? Where does the Hub run today?
### Findings
1. Governance conflict: `MASTER_PLAN.md:16-18` (7 Nov, M2P-209 and M2P-213) makes one Codex `gpt-6.1-sol` the sole lead. `MASTER_PLAN.md:21` and `:339`, AGENTS.md and CLAUDE.md still describe the Claude manager. A plan must name the authority before it dispatches anyone.
2. Goal 2 is paused (M2P-250, `MASTER_PLAN.md:466`, commit a135127). Parts E, K, S and M are accepted in the lab, V1 is not, and no product source has been admitted. The mem-watchdog (pid 17633) is still running and no cleanup record exists.
3. Hub 734fc0a is a single AGPL package with one workspace member, `compute`, and no TODO markers. Its API is about 20 HTTP routes, with the protocol package under `hub/protocol`. The "frozen" mirrors have all drifted from `hub/` (about 122 entries for `teslatlas-protocol`, 9 for `teslatlas-compute`, 147 for `teslatlas-sdk-typescript`).
4. Several documents contradict the code or each other: the HA profile pin, the plan's workspace and App-dependency claims (`MASTER_PLAN.md:386` and `:341`), the App release state, the lab return date, and the `clean-development` version.
5. Five root entries (`src/`, `sites/`, `child-local-files/`, `.codex/`, and `provenance-manifest.json/` as a directory) are empty, untracked and not ignored. `~/Desktop/TESLATLAS-DEV.md` is missing. Registration of this project with `clean-development` is unverified.
- Corrections applied: 4. `discovery.rs:24` is only a doc comment, so "discovery pins 1.3.0" is downgraded to an open question. A workflow directory exists only in vendored `app/vendor/rustsec-advisory-db`, so there is no product-owned CI. The `teslatlas-protocol` mirror diff count is 122 (the slices said 85 and 123). The "no Hub checkout" note from INV-lab was a worktree artefact; the checkout exists at the live path.
- Open questions: which `hub-sync-v1` version the Hub actually serves, whether the Home Assistant handshake works against 1.3.0, whether the viewer and the mirrors are archived on GitHub, whether 734fc0a is still the deployed line, and where the Hub runs.
- Detail: `.plan/work/assessment.md`. I did not write to `ASSESS-v2/`.
