# PLAN-v2 revision round 1 - change log (one line per item)

Revision of plan commit 8c8165d; no second reset (reset commit 20946b6 kept).

## A. Astra critique (.plan/work/VAL-v2/result.md)
A1 - every acceptance block now has `- repo: hub|teslatlas-home-assistant|workspace`, files and verify relative to that root; receipts always in workspace `.plan/work/` - all `.plan/milestones/*.md`, ARCHITECTURE.md Conventions
A2 - name policy runs from the hub root; placeholders replaced (`HubServiceLifecycleTests`, `part-check.sh V1`, `scripts/gate.sh syntax`); negative rg written `rg ...; test $? -eq 1` - M01, M02, M05, M07, ARCHITECTURE.md
A3 - new rows: root dotfiles to hub-ops, `LICENSES/**`, `RELEASE_SIGNING_KEY.asc` and legal paths to hub-legal (G only), docs split around `docs/legal`/`docs/governance` - ARCHITECTURE.md
A4 - M01-T05 admits the union of every latest-round transfer manifest (E, E2b, K, K2, S to S4, M4) incl. application, runtime, migration and fixtures; T06 extends the consolidated `admitted-M01.sha256`; DoD checks it - M01-goal2-parts.md
A5 - quiet-read and confirmation path removed; source credentials disabled for the whole plan; windows with hard expiry, auto stop, restart and handback tests - M02-token-guard.md (renamed from M02-refresh-owner.md)
A6 - external `Review:` item for App M05 phone acceptance in M08; scope text updated - M08-beta-acceptance.md, master-plan.md
A7 - M05 split into dirty-side sheets (T02), fresh clean-side writers (T03), admission (T04) and an independent comparison review (T06) - M05-independence.md
A8 - one cold plus three comparable warm runs, warm median reported separately, re-measured on the accepted build (new T07) - M03-import.md
A9 - new M06-T03 (service schedule, config, CLI trigger) and M06-T04 (Mac app Back up now and schedule settings); journey 5 runs through those flows - M06-backups.md
A10 - <open security finding> DoD now covers authenticated generations and path substitution, no plaintext staging, owner refresh token and Fleet private key exclusion - M06-backups.md
A11 - admission tasks own `provenance-manifest.json` updates; layout, provenance and strict naming required after M01, after M05 and on the beta commit (`scripts/gate.sh full`) - M01, M05, M08
A12 - SDK checks now `npm run protocol:check && npm run typecheck && npm test` - M00, M07, ARCHITECTURE.md
A13 - runbook path `docs/operations/beta-side-by-side.md`, neutral wording; aliases reconciled through `scripts/name-policy/allow.json` entries, hidden, removal in BACKLOG - M08, M05-T05, ARCHITECTURE.md Conventions, BACKLOG.md
A14 - M00-T07 moves MASTER_PLAN to `.plan/archive/MASTER_PLAN.md`; verify is `scripts/gate.sh governance` (pointer, archive, obsolete rules absent, standing rules present) - M00-foundation.md
A-seq1 - M00-T04 exempt from "M01 first" - M00, master-plan.md Order
A-seq2 - protocol is the contract source (no dependency on api); M07-T01 prerequisite named for all API/protocol/SDK/HA tasks - ARCHITECTURE.md, M07, master-plan.md
A-seq3 - M05 overlap exclusion extended to M06 and M07; shared-file serialisation list added - M05-T03, ARCHITECTURE.md
A-seq4 - M02-T06 review approval is a precondition of the first window (T07) and every later window - M02, master-plan.md Order
A-dod1 - per-repository gate scripts: M00-T09 (hub), T10 (HA), T11 (workspace) with DoD items - M00-foundation.md
A-dod2 - HA floor suite DoD and Hub-side journey-6 invalidation task (M07-T05) - M07-clients.md
A-dod3 - App M05 external item, final-commit gates and receipt re-validation (M08-T05) - M08-beta-acceptance.md

## B. G's round-2 answers
B1 - own login only, source token disabled with no enabling path, G-approved code-enforced windows, rollback runbook, restart and resumption tests, review before first window, each window a G gate - M02, M04-T04, M06-T05, M08-T03/T04
B2 - beta host Mac plus macOS 13 guest; Linux, Docker and VPS to BACKLOG - master-plan.md, BACKLOG.md
B3 - G2-7 and non-beta G2-5 to BACKLOG, G2-10 stays (M05); MASTER_PLAN archived by M00-T07 with verified pointer and kept rules - M00, DECISIONS.md
B4 - collection is Legacy on own login only; MyTeslaMate, Teslemetry, Tessie, Fleet polling to BACKLOG - M04, BACKLOG.md
B5 - mechanical workspace task M00-T12 moves src/, sites/, child-local-files/ to the Trash with MANIFEST.txt and CLEANUP.md rows - M00-foundation.md

## C. Cross-plan interface
C1 - H1 (M07 DoD "H1 frozen contract", M07-T06), H2 (M07 DoD "H2 journey 6", M07-T07), H3 (M08 DoD "H3 beta window", M08-T04) with profile names and versions; M08 external App M05 item - ARCHITECTURE.md Interfaces, M07, M08

## Percentage
current: 7% (90 DoD items, 7 ticked with evidence; was 9% on 69 items in round 1)

# Revision round 2 (narrow, Codex review-1.md) - no reset, DEC-001 edited in place
N1 - STATE.md Re-baselines now "from 0% to 7% (DEC-001)"; DEC-001 gains a weighting line noting draft 1 showed 9% on 69 items before revision 1 added items (now 7% on 91) - .plan/STATE.md, .plan/DECISIONS.md
N2 - new M08 DoD item `scripts/gate.sh syntax && scripts/gate.sh governance` (repo workspace); M08-T05 text and verify run both workspace gates - .plan/milestones/M08-beta-acceptance.md
3 - private evidence: Conventions route raw real-Hub, drive, token-window and diagnostic evidence to ~/dev/machine/records/teslatlas/hub-evidence/<task-id>/ (0700, internal), .plan/work keeps redacted attestations with hashes and paths; DoD lines, acceptance bullet, verify (dir exists, mode 700) and files updated for M02-T07, M03-T02, M03-T07, M04-T04, M06-T05, M07-T07, M08-T03, M08-T04; DEC-001 evidence line - .plan/ARCHITECTURE.md, M02, M03, M04, M06, M07, M08, .plan/DECISIONS.md
Percentage: current 7% (91 DoD items, 7 ticked; M08 now 13 items, 1 ticked, 8%)
