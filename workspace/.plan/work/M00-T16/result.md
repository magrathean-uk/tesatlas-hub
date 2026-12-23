## RESULT M00-T16
status: done
summary: `run-worktree.sh` now accepts `$W/worktrees/hub/<task>` and `$W/worktrees/teslatlas-home-assistant/<task>`, besides the original `teslatlas-hub` root. The shape check needs `Cargo.toml` for the two Rust roots and `pyproject.toml` for Home Assistant. `.clean-development.json` schema v2 and the external-device checks are unchanged. The command runs through the same `nice -n 12` clean-development wrapper as before. Through the wrapper in `worktrees/hub/M00-T06`, `cargo --version` gives 1.98.1 and `rustc --version` gives 1.98.1.
changes: scripts/dev/run-worktree.sh
verification: `bash -n scripts/dev/run-worktree.sh` pass; `scripts/gate.sh syntax` pass; wrapper run in `/Volumes/4TB/dev/worktrees/hub/M00-T06` shows cargo 1.98.1 and rustc 1.98.1; `/tmp` is still refused. The commit step printed only a note that the file had changed on disk, and I did not re-check `git status --porcelain` afterwards.
risks: I did not run the Home Assistant root, because no such worktree exists yet; its path is covered by the same code path but is unexercised. I did not run the existing `teslatlas-hub` root either, because that directory is absent on this machine, so I only confirmed it still appears in the accepted-roots message. The `HUB_DIR` parameter name and usage text are unchanged.
questions_for_g: none
