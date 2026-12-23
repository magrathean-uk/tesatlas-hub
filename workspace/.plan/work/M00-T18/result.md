## RESULT M00-T18
status: done
summary: All four review items are fixed in the shim, with a regression test for each. The shim now accepts launchers only after its own PATH entry. CDPATH is neutralised and PATH and extra-root parsing no longer globs. Injected `--add-dir` flags go before `--`, and operands after it pass through untouched.
changes: scripts/dev/codex-shim/codex, scripts/dev/test-codex-shim.sh (commit f7c0516; codex2 unchanged)
verification: `bash scripts/dev/test-codex-shim.sh && scripts/gate.sh syntax` on f7c0516 - pass (17 ok lines, gate syntax PASS); `git status --porcelain` empty
risks: If the shim directory is not on PATH (run by path), any launcher outside it is accepted. The criteria did not cover that case.
questions_for_g: none

### Findings
1. codex:16 launcher order - fixed; regression case `after-shim`.
2. codex:34 CDPATH - fixed (CDPATH unset); regression case `cdpath`.
3. codex:57 globbing - fixed (`set -f`); regression case `glob-extra` (`/bi?` stays literal).
4. codex:59 `--` placement - fixed; regression case `terminator`.
