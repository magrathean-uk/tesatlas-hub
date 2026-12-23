# PLAN-v2 revision round 2 (Hub plan), narrow

Do NOT run scaffold.sh --reset; edit in place on this branch (head 9a4899e) and update DEC-001 in place. Fix exactly these three items from the Codex review `.plan/work/PLAN-v2/review-1.md`, nothing else, and log one line each in notes.md:

1. N1: the STATE.md re-baselines line becomes "from 0% to 7% (DEC-001)" (plan v1 was the empty scaffold; the App plan uses the same form). In DEC-001 add one line on the weighting basis, noting that draft 1 showed 9% on 69 items before the revision added DoD items.
2. N2: add the workspace gates (scripts/gate.sh syntax and scripts/gate.sh governance, as M00 defines them) to M08-T05's verify line and to M08's Definition of Done, so the final-commit check covers every repository.
3. Private evidence: raw real-Hub, drive, token-window and diagnostic evidence never goes into .plan/work/, a repository or a 4TB worktree. It stays on the internal drive under ~/dev/machine/records/teslatlas/hub-evidence/ (mode 0700); the plan and .plan/work keep only redacted attestations, hashes and paths. Change the receipts routing in ARCHITECTURE.md (line 56 area) and every DoD or acceptance line that would store raw evidence in .plan/work.

Then run percent.py --repo . --check and commit the plan files as in the brief.
