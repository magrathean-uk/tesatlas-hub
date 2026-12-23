## RESULT M00-T18
status: done
summary: Added the codex shim, the `codex2` relative symlink and the fake-launcher test. Every criterion is met.
- The shim resolves `--add-dir DIR` and `--add-dir=DIR` to physical paths and passes everything else through unchanged.
- It adds `PLAN_CODEX_EXTRA_WRITABLE` directories only under workspace-write, and exits 127 with a one-line error when no real launcher is found.
changes: scripts/dev/codex-shim/codex, scripts/dev/codex-shim/codex2 (symlink to codex), scripts/dev/test-codex-shim.sh
verification: `bash scripts/dev/test-codex-shim.sh` pass (13 checks, 0 FAIL); `scripts/gate.sh syntax` pass; both run on the committed head; `git status --porcelain` empty.
risks: 1) Extra writable dirs are appended at the end of the argument list, so a trailing `--` or a positional prompt before them depends on Codex's parser accepting flags after positionals. 2) The shim also recognises `--sandbox=workspace-write`, which goes beyond the criteria wording. 3) The test covers the shim only with a fake launcher; no real Codex run.
questions_for_g: none
