## RESULT M01-T05
status: done
summary: DEC-023 applied in 3ed2c15 on task/M01-T05-admit-ekms. The two count entries were removed, the seven binary fixtures pinned and the g24_m2_recovery.rs legacy_names:: reference listed. The name-policy strict gate now reports 0 errors.
changes: scripts/name-policy/allow.json, scripts/name-policy/pins.json (one commit, pathspec only; no push)
verification: verify-name-policy.py --strict pass (0 errors); verify-repository-layout.py pass; verify-provenance.py pass; shasum -c admitted-M01.sha256 from the worktree root pass (66 of 66); gitleaks git main..HEAD pass (no leaks); cargo skipped per brief
risks: none
questions_for_g: none
