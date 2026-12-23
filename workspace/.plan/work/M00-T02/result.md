## RESULT M00-T02
status: done
summary: All five criteria checks ran once each under the heavy-build lock at hub sha fdf932b63ff03f3815f82ba0476a5e1342815ddb. Checks 1 to 4 pass. Check 5 fails as the criteria write it: `typecheck` exits 2 and `npm test` exits 1, both because `hub/sdk-typescript/dist/` is not built. A supplementary `npm run build` then passes typecheck (exit 0) and tests (257 of 257).
changes: .plan/work/M00-T02/receipt.md (overwritten; it supersedes the earlier partial receipt). Git-ignored output only: hub/sdk-typescript/node_modules (npm ci), hub/sdk-typescript/dist (supplementary build). Nothing in hub/ was edited.
verification: cargo check --locked: pass, exit 0, 26 s. cargo clippy --locked --all-targets -D warnings: pass, exit 0, 40 s. cargo test --locked -p teslatlas-compute: pass, exit 0, 4 s (44 tests). tools/check via run.sh hub-protocol: pass, exit 0, 96 s (65 of 65 runs). SDK protocol:check: pass, exit 0, 1 s. SDK typecheck: fail, exit 2, 2 s. SDK test: fail, exit 1, 4 s. Supplementary after build: build, typecheck and test all exit 0. Receipt verify (test -s): pass.
risks:
- Gate miss (mine): I started checks 3 and 4, and the supplementary build, at pre-check loads of 12.11, 13.22 and 12.91 without the `sleep 300` recheck. Load stayed below the core count throughout and the watchdog was S.
- Check 5 needs `npm run build` first; the criteria command sequence omits it, and `pretest:unit` did not fire under npm 12.2.0.
- Failing items: hub/sdk-typescript/tests/typecheck/public-package-api.ts:1, :2, :18; tests/unit/package-surface.test.ts (2 tests). All trace to the missing dist/.
questions_for_g: Should the M00-T02 check-5 command become `npm run build && npm run typecheck && npm test`, or should the build be made a pretest step that npm 12 runs? I recommend adding the explicit build step to the criteria.

### Findings
- Logs: /Volumes/4TB/machine/cache/builds/c-77b73e6416cf/teslatlas-M00-T02/ (check1 to check5, supp-5-*). Receipt: .plan/work/M00-T02/receipt.md.
- Totals: cargo wall time 70 s across checks 1 to 3. No cargo reruns. No HOLD or exit 75 from the lock.
