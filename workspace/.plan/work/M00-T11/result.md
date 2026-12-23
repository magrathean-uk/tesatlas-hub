## RESULT M00-T11
status: done
summary: Added scripts/gate.sh with `syntax`, `governance` and `all` modes.
summary: `syntax` runs `bash -n` on every `scripts/**/*.sh` and then the plan check (`percent.py --check`).
summary: `governance` checks every listed condition. An rg exit 1 counts as absent, and any other non-zero rg exit fails the gate.
summary: The "clean-room" or "Clean-side" requirement passes if either string is present.
changes: scripts/gate.sh
verification: `bash -n scripts/gate.sh && scripts/gate.sh syntax` PASS on the committed head. `git status --porcelain` is empty.
risks: `governance` currently FAILS on this branch, which is expected: MASTER_PLAN archive, docs removal and AGENTS.md/CLAUDE.md edits belong to other tasks. The plan check calls `percent.py` under `$HOME/.claude/skills/plan`, so the gate breaks if that skill moves.
questions_for_g: none
