claude: subtype success, is_error false, turns 29

I wrote the audit to `.plan/work/PLAN-AUDIT/open.md`. It lists 40 open tasks, of which about 10 need G. I did not use the Haiku Explore subagents; I read everything directly.

## RESULT PLAN-AUDIT
status: done
summary: 40 tasks are really open across M02 to M09 and the named BACKLOG sections: 12 already known, 3 finished but not landed, 4 in the named BACKLOG sections, 6 in "Now", 12 milestone rows and 3 new M05 closers. About 10 need G: M09-T07, the release, M03-T07, M04-T04, M06-T05, M08-T04, M09-T14, NOW-5, NOW-4 (via the manager chat) and M08-T06 (partly, the phone journeys). About 25 rows show done on hub main but todo in the plan, and the file lists them with commits.
changes: .plan/work/PLAN-AUDIT/open.md, .plan/work/PLAN-AUDIT/progress.md
verification: git log, merge-base --is-ancestor and git grep on hub main 6e81ab76, pass. The four repository gate scripts run read-only on main all pass: layout, provenance, name-policy --strict and own-code.
risks: 1) The 3 finished-but-unlanded items (WINDOW-DRIVE-GRACE, STREAM-PACE, M03-T27a) sit only on integ/20261121d until the night suite lands them. 2) M08-T02 to T06 may be partly superseded by DEC-191 and the install builds; I counted them open because no receipt folders exist. 3) NOW-2 (orphan keyring) is judged open because no commit names it, which is weaker evidence than a diff.
questions_for_g: none
### Findings
- M05 Definition of Done: items 1 to 4 are still open. They close with M05-T09 (gap-list DEC-070 column and exclusion DEC, paper only), an M05-T03 re-run at a frozen later commit (only the 10 Nov pass at 4f98f22 exists), and M05-T10 (the DEC-158 changelog line plus a re-run of the four gates; G already said "Legal: yes"). M05-T04 shows `active` but is done at 375226f1 and 6e67cae0.
- Five open tasks that need neither G nor the takeover and avoid the ISS106, M03-T27/T28, EGRESS-RESPONSE-END and FLAKE-TIMING files:
  1. FIX-UPGRADE-RO2 (the Start preflight and never-configured check still use `open_read_only`; a partial branch exists at eb7d7e4c).
  2. NOW-1 and NOW-2 as one task (`src/storage/setup_marker.rs`: refuse an unreadable catalogue beside a keyring, and recover an orphan keyring).
  3. M05-T09 (gap-list DEC-070 column and exclusion DEC).
  4. M05-T03 re-run (read-only own-code check, other vendor, on a frozen post-integration commit).
  5. NOW-6 (docs drift: `hub/Cargo.toml`, `hub/AGENTS.md`, `ENVIRONMENT.md`).
  - NOW-7 is a spare.
  - WINDOW-GRACE-EDGES and STREAM-STOP-ALLOWANCE are excluded because they share `controller.rs` and `authority.rs` with ISS106a.
