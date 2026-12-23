## RESULT INV-goal2-parts
status: done
summary: Goal 2 is paused by M2P-250 (8 Nov). Parts E, K, S and M are accepted and transferred into the lab integration candidate, not into a hub commit. V1 is not accepted (last state: Claude-1 phase 5, outcome unrecorded). V2 is provisional and waits for V1. M2P-247 to 249 are in the lab rulings only; the QD redesign was granted one cycle (M2P-248) and then paused.
changes: none to the repo. Notes written to `/Users/owner/dev/source/teslatlas-service/.plan/work/INV-goal2-parts/notes.md` (147 lines, full evidence).
verification: 10 read-only shell commands (`ls`, `cat`, `wc`, `head`, `rg`, `git log -- .plan`), all pass; Read on MASTER_PLAN 14-31, 494-511 and rulings 460, 491, 540-550. Nothing built or tested; no hub checkout in the worktree, so hub shas are unverified.
risks: (1) Status cells cite five different hub shas; HEAD unchecked, so some cells may be stale. (2) V1 and the QD jobs may still be running after M2P-250; no stop record found. (3) The `.plan/` scaffold is committed although AGENTS.md forbids plan files in repos.
questions_for_g: Should the `.plan/` scaffold be removed (it is unpopulated and unreferenced)? Do you want M2P-250's job stops verified before anything else runs?

### Findings

1. exists
- Repo: `docs/development/MASTER_PLAN.md` (588 lines; Goal 2 at 337; Work table 494-511), `AGENTS.md`, `docs/development/ENVIRONMENT.md`, `BOOTSTRAP.md`, `scripts/`, `.plan/` (scaffold, commit `8962c85`). No `hub/` in worktree.
- Lab (4TB, outside git): `v7/G2-4/M2-prep/` (part folders, `coordinator-rulings-m2prep-20261027.md`, `integration/`), `v7/G2-4/M0`, `M1`, `spec-g2-4-v6.md`, `v7/independence/cleanroom/` (C1 to C11, C10-spec-r11.md:680 Part S), `mirrors/` (m2e2, m2k, m2s, m2m, m2v1, m2v1f, m2v2a, m2v2b, m2demo candidate).
- Parts: E credential envelope; K key custody; S store and fence; M format migration and exports; V1 vault and refresh seams; V2 entry paths, sign-out, status, logging; GUI (`part-GUI/`, scaffold only). Part headings in `C10-spec-r11.before-M2P-66.md` lines 586, 617, 673, 740, 825, 856.

2. works
- Transfer records: `integration/E/TRANSFER.md` (accepted M2P-32, 27 Oct), `K/` (M2P-40, 28 Oct), `S/` (M2P-50, 28 Oct), `S4/` (31 Oct), `M4/` (1 Nov, 50 lines). Confirmed by `head` and `wc -l`.
- Part M accepted M2P-95 (<time>, `v7/handover-archive/PASSOVER-goal2-20261028.md:365`); Part S accepted in full (`RESUME-goal2-20261013-2220.md:503`).
- Work-table cells (G2-0 done; G2-1 done; G2-3 done except GUI device list; G2-10 in progress) read at `MASTER_PLAN.md:500-510`. Plan claims, not checked against hub.

3. broken
- `.plan/STATE.md:10`, `.plan/milestones/M00-foundation.md:24,27`: unfilled `<title>` template placeholders; `overall: 0%`.
- QD paths in rulings lines 545 and 547 (`R/qd-controls-...`, `R/qd-control-redesign-owner-proposal/scope.json`): `lab:R/` absent at lab root; not found by rg in `lab:v7`.
- `orchestration/V1/landed-deltas.md` (M2P-205 (e)): not present in the listings I read; not searched directly.

4. dead candidates
- `.plan/` scaffold: no reference from `docs/`, `scripts/`, `README.md`, `CONTRIBUTING.md` (rg). `AGENTS.md:7` forbids plan files in repos.
- Lab backups: 128 `.before-*` files in `M2-prep`; 155 backup or `pre-r` files in `independence/cleanroom` (counts from `ls | grep -c`). Superseded snapshots; deletion needs Trash plus manifest.
- Quarantined evidence, keep by rule: `part-E-r1-quarantined`, `part-M-r1-quarantined`, `mirrors/m2e-r1-quarantined`, `m2m-r1-quarantined`.
- Stale cell: `MASTER_PLAN.md:503` (G2-3, "Next: G2-10 bulk C1", hub@f269f66).

5. contradictions
- `AGENTS.md:7` (no plan files in repos) vs `AGENTS.md:122-123` (state lives in `.plan/`) vs committed `.plan/`.
- `MASTER_PLAN.md:20-23` (manager plus Claude lanes) vs `:16`, `:18` (Codex lead, M2P-209/213); `:399` (Opus review, Sonnet implement, 11 Oct) superseded, unmarked.
- `MASTER_PLAN.md:504` (G2-4 cell) says "QD redesign stopped before qualification"; omits M2P-247, 248, 249. Row 465 grants one cycle; row 466 pauses.
- M2P-250 (`MASTER_PLAN.md:466`) has no lab ruling; the plan is the only record.
- `MASTER_PLAN.md:423` (16 Oct pause until owner says resume) has no dated resume row; later rows show work continued (inferred resume).
- Cells cite different hub shas for overlapping state: `215b56b`, `f269f66`, `734fc0a`, `a3c39fa`, `74e4e77` (G2-10 cell also describes `ad67816`, `9f5e783`).

6. open questions
- Which owned jobs were stopped after M2P-250? Candidates: V1 Claude-1 phase 5 (started 7 Nov 19:09:40 GMT, rulings line 491), Source20 writer (M2P-249), QD code cycle (M2P-248). Settle: `.done`/`.pid` files in `part-V1*`, `part-V2`, `integration` outdirs.
- V1 outcome after 7 Nov: no ruling after M2P-220; rulings file ends at M2P-249. Settle: `orchestration/V1/landed-deltas.done`.
- "33/43 bars" are not defined in any text read (gate for full acceptance). Settle: rg `33/43` across `v7/G2-4` spec and acceptance files.
- QD `R/` tree: inferred under the hub worktree (`W/worktrees/teslatlas-hub`). Settle: `ls /Volumes/4TB/dev/worktrees/teslatlas-hub`.
- Hub HEAD and whether any part has a hub commit: settle with `git -C <hub checkout> log --oneline -n 20` against `integration/*/transferred.sha256`.
- Part GUI and G2-4 M1: no acceptance record found in the text read.
- Neighbouring area: G2-2 R-E on `<lab-vm>` and AppKit runs wait on owner actions (`MASTER_PLAN.md:502`); outside this slice.

Rulings in notes: clean-room rules (11 items) and admission path (9 steps) are in `notes.md`. Key points: writers get stubbed mirror plus interface sheet only; read fence; fresh sessions not resumes; reviewers from the other family; part transfers into `integration/`, then a single pathspec commit in the hub with no push. M2P-247 stops the QD control runner after two failed approaches; M2P-248 grants one fresh bounded cycle (new drivers, controller, extractor, mediator; two reviews; one chain; unarmed code); M2P-249 adopts seven Source20 repair records and does not touch QD.
