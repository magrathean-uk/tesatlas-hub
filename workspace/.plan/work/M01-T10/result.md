## RESULT M01-T10
status: done
summary: The shim now adds `-c sandbox_workspace_write.network_access=true` when `PLAN_CODEX_NETWORK=1` and the arguments select workspace-write. The flag goes before any `--` terminator. Read-only and unset runs are unchanged. The header gives the reason and the guard. Four new test cases cover workspace-write, read-only, unset and placement before `--`.
changes: scripts/dev/codex-shim/codex, scripts/dev/test-codex-shim.sh (commit 3af26e6)
verification: `bash scripts/dev/test-codex-shim.sh` pass (0 FAIL); `scripts/gate.sh syntax` pass; `git status --porcelain` empty
risks: The guard (writer briefs forbid fetching external code, the fence audit flags fenced names) is enforced outside the shim, so the shim does not check it.
questions_for_g: none
