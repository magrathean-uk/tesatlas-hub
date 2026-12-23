## RESULT INV-lab
status: done
summary: Goal 2 (Hub and App v7) is paused by the owner's 8 Nov stop (M2P-250, MASTER_PLAN.md:466). Parts E, K and S are accepted and Part M was accepted on 1 Nov; V1 is blocked. No product source is accepted or integrated. The checkpoint names no next development step; it only lists cleanup of owned jobs and temp resources.
changes: .plan/work/INV-lab/notes.md (new, under the permitted work directory). Nothing else touched.
verification: git log --oneline -6 (pass); git show --stat a135127 (pass); rg on MASTER_PLAN.md and the lab passover/handover (pass); ps -axo (pass); ls on lab, locks, v7, travel and M2-prep (pass); clean-development doctor (pass, output cut at 40 lines); ls -d hub (fail, no Hub checkout in this worktree).
risks: The mem-watchdog (pid 17633) is still running after the stop. The heavy-build lock holder is unknown. The Hub SHA trail is inconsistent across records, so Hub state cannot be stated from them.
questions_for_g: none
### Findings
1. exists
- Goal 2 plan: docs/development/MASTER_PLAN.md:337 (section), :343 decisions, :436 authorisations, :494 work, :512 targets, :573 milestones.
- Checkpoint row: MASTER_PLAN.md:466 (M2P-250). Commit a135127 adds it and changes the G2-4 row at :504; the full text of that change was not read.
- Lab root /Volumes/4TB/dev/lab/teslatlas-v7: locks/, mirrors/, v7/ (28 entries), build/, build-receipts/, runs/.
- Programme records: v7/handover-archive/PASSOVER-goal2-20261028.md (latest entry about line 538, 7 Nov) and passovers 20261031 and 20261102; v7/G2-4/M2-prep (196 entries).
- Watchdog: v7/G2-1/tools/mem-watchdog.py (log mtime 8 Nov 09:33).
- Travel records: <travel records>.
2. works
- Part E, K, S accepted and transferred at the 28 Oct handover (passover lines 136-145). Candidate `cargo check --all-targets` rc 0 and `g24_m` 46 passed, per that section; not re-run.
- Part M accepted as M2P-95 on <time> (passover line 365). The first draft was quarantined as M2P-52; v7/G2-4/M2-prep/part-M-r1-quarantined is still on disk.
- Part E r1 quarantined: v7/G2-4/M2-prep/part-E-r1-quarantined.
- Watchdog runs: ps -axo shows pid 17633, elapsed 1-19:06; log written 8 Nov 09:33.
- Lab top level listed (ls -la, 32 entries).
- Hub checkout: absent from this worktree (ls -d hub failed).
- clean-development doctor (command ran; output cut at 40 lines): no FAIL lines shown.
3. broken
- Passover 20261102, section 7, names /Users/owner/dev/machine/state/<travel-folder>/lab/teslatlas-v7/v7/handover-archive/PASSOVER-goal2-20261028.md. That path does not exist (ls).
- Hook reported "clean-development lifecycle registration/cleanup failed". The doctor output I read does not show it; it may sit beyond line 40. Unresolved.
- V1 not accepted: round 7 blocked on 6 Nov (tree does not compile, passover line 514); round 9 review unconsumed (line 538).
4. dead candidates
- v7/handover-archive/travel/return.sh beside its applied copy: inferred dead after the return (<date>).
- v7/handover-archive/travel/depart.sh and its earlier copy (<date>): inferred dead after travel.
- v7/handover-archive/route-test.zsh: rg -l 'route-test|return\.sh' over handover-archive (head -8) did not list it; not exhaustive.
- v7/G2-1/tools/mem-watchdog.py.bak-20261012-ps-timeout and .bak-20261013-loop-guard: backups of a running tool.
- v7/G2-4/M2-prep/*.pid (c10-r11-* runs): liveness not checked.
- locks/tcq/: empty directory.
- Stale, not dead: TAKEOVER-goal2-* (Oct) and RESUME-goal2-20261013-2220.md (182 KB).
5. contradictions
- MASTER_PLAN.md:428 says return on <date>; the applied record says <date>.
- Two wind-down records with different ids and no link: M2P-208 (passover line 538, 7 Nov) and M2P-250 (MASTER_PLAN.md:466, 8 Nov). The passover has no 8 Nov entry, and M2P-250 has no hits in v7/handover-archive, v7/notes or v7/G2-10.
- MASTER_PLAN.md:8 headline "Hub and App v7" vs :16 "App/Goal 1 ... excluded".
- Passover line 136 "Hub repo unchanged at 734fc0a" (28 Oct) vs later Hub SHAs in the plan (:428 ca18ea1, :432 dbef2ab). Not strictly contradictory, because the passover is dated earlier.
6. open questions
- Who holds locks/heavy-build (0 bytes, mtime 8 Nov 05:29)? Read the lock helper in v7/G2-1/tools for the holder format, or lsof on the lock path.
- Should mem-watchdog.py (pid 17633) keep running after the M2P-250 stop? Check the owned-job list and run-job records for a live Hub job.
- Did the M2P-77 gitleaks baseline commit land? Check git log and the exception list in the Hub checkout (path not in this worktree).
- Status of M2P-218 (MASTER_PLAN.md:464) and M2P-248 (:465): no run directories or receipts found by name in M2-prep; the rulings file was not opened.
- Where is the M2P-250 cleanup record? None found in passovers or notes.
- Is 734fc0a an ancestor of current Hub HEAD? Run git merge-base --is-ancestor in the Hub checkout.
- Re-run clean-development doctor without the 40-line cut to settle the lifecycle failure.
- Neighbour: omitted.
