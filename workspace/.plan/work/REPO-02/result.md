## RESULT REPO-02
status: done
summary: Tooling and guidance now describe two repositories (hub and App). `run.sh` has `hub-home-assistant` and the old names exit 2 with pointers. `run-worktree.sh` accepts `home-assistant/` inside a hub worktree only. `clone-children.sh` clones only hub and app. The `run.sh` resolution check could not run live (see verification).
changes: scripts/dev/run.sh, scripts/dev/run-worktree.sh, scripts/clone-children.sh, docs/development/ENVIRONMENT.md, README.md, AGENTS.md (scope bullets only), .clean-development.json. Commit 3670784.
verification:
- `bash -n` on the three scripts: pass.
- `test-codex-shim.sh` and `test-with-heavy-build-lock.sh`: pass.
- `.clean-development.json` parses as JSON: pass.
- `scripts/dev/run.sh teslatlas-home-assistant pwd`: prints the pointer to `hub-home-assistant` and exits 2, as intended.
- `scripts/dev/run.sh hub-home-assistant pwd`: not runnable live. `run.sh` resolves the workspace from its own location, and this worktree has no `hub/` checkout. The error was `cd: .../REPO-02/hub/home-assistant: No such file or directory`. By code, from the main checkout it resolves to `/Users/owner/dev/source/teslatlas-service/hub/home-assistant`, which exists. The main checkout's own `run.sh` is the old copy until this commit merges.
- grep for `teslatlas-home-assistant`: only the pointer line in `run.sh` and the stale-copy notes in the docs, README and AGENTS.md.
risks:
- I removed the `public-docs` entry from `clone-children.sh` and the README table, because the brief says only hub and App are cloned. Restore both if you want it kept.
- I added `hub/edge/target` and `hub/viewer/{dist,node_modules}` to the clean-development lists as a best guess. I did not check what those packages actually build.
- The HA marker in `run-worktree.sh` assumes the path shape `<root>/<task>/home-assistant`, which I inferred from the existing code. I did not run it.
questions_for_g: none
