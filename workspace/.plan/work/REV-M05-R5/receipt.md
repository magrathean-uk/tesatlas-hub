# REV-M05-R5 receipt: gap-list row 5 (collector timing, streaming, auth fuse and refresh)

Reviewer: fresh context, read-only. Wrote none of the code or records. No builds, tests or git writes; no code quoted.
Lab base: `v7/independence/cleanroom/` (B2 = `B2/`, fix round = `B2-fix/`, proofs = `B2-proof/`, `B2-proof2/`, round 3 = `B2-round3/`). Hub = `hub/`.

## 1. Scope map

Audit row 5 (audit-20261010.md, comparison units; work order C3, C4, C5):
- C3 collector cadence and scheduling: `src/collection/collector*` (scheduler, tick, owner_supervision, authentication, loop_waiting).
- C4 stream handling: `src/collection/tesla_stream*` (wire, session, recovery, echo).
- C5 auth fuse and refresh: `src/auth/legacy_auth*`, `src/auth/credentials*`, `src/auth/fleet_credentials*`, `src/api/owner_api/legacy_requests.rs`, plus store `src/storage/db/{auth_state,legacy_credentials,collector_state}.rs`.

f576e79 (parent d71d98b, tree 67993019; 202 files, +112157 -11255) touches all three: collector files, tesla_stream, legacy_auth/* (attempt, authority, effective, endpoint, http_date, rejection, schedule and tests), credentials*, fleet_credentials*, owner_api/legacy_requests.rs, auth_state/collector_state/legacy_credentials. It also carries readiness/API/CLI/storage/docs, which are B2 scope beyond row 5. Row 5 is therefore C3 + C4 + C5 (the gap list names only some paths; C3 and C4 are the collector and stream halves).

## 2. Receipt table

| Entry (results file key or record) | Reviewed | Independent? | Verdict | Frozen input vs f576e79 |
|---|---|---|---|---|
| C5-review-upstream (`B2/final-run-results-20261013.json`) | C5 code vs upstream: 17 findings, 11 INDEPENDENT, 6 SAME-FACTS, no VERBATIM left; wire, endpoint, schedule, attempt, rejection, legacy_requests, store | Yes: comparison reviewer, not writer; family not stated in the record | independent | No tree hash recorded. Run on 2026-10-13, before the fix round. Fix passes then changed credentials, auth_state, legacy_auth state/rejection/endpoint. Not identical to the admitted tree; not shown to be unaffected. |
| C5-review-tests (same file) | C5 test adequacy, 16 findings (2 blocking C5T-01/02) | Yes (separate reviewer) | changes_needed | Pre-fix tree, no hash |
| C5-review-spec (same file) | C5 vs spec, 20 findings (2 blocking C5-B1 identity pruning, C5-B2 manager stop state) | Yes | changes_needed | Pre-fix tree, no hash |
| B2-review-codex (same file, string) | Codex review of C3/C4/C5 and cross-cutting: R01 to R12 | Yes: Codex, other family from the Claude writer | blocking items R01-R03 | Pre-fix tree |
| No C3 or C4 upstream comparison entry | none in the results file | - | - | C3 and C4 have no comparison receipt at all |
| Round 3 units (`B2-round3/units-round3.json`) | Opus per unit C2, C3, C4, C5, X-dataloss | Yes | C3 changes_needed (1 blocking), C5 changes_needed (should), C4 approve | Tree after P1-P5 and P3b, before R3 fix passes |
| Round 3 lenses (`lenses-round3.json`) | secrets, resources, compat, migrations, integration | Yes | compat, migrations, integration changes_needed (should) | same |
| Codex round 3 (`B2-round3/codex-round3.md`) | Codex on its round-2 items (R01 to R12 plus 4 regressions) | Yes, Codex | approve, all closed | Static review, not stated which tree |
| R3 fix checks (`B2-fix/R3/{opus,codex}-*check.*`) | apply, fix2, fix3, fix4, fix5 | Yes, Opus and Codex | final: fix4 approve (both), fix5 approve (Codex) | Hub tree 14b90a54 after fix5 |
| P6 precommit check (`B2-proof2/precommit-20261019/codex-check.md`) | delta d03bab37 to final tree bf076937 (4 test files, manifest, survivor report) | Yes, Codex | changes_needed (1 medium, R3-LIVE-HEALTH equivalence claim) | Final tree bf076937; the only review of what f576e79 admitted |

Proof, not review: `B2-proof2/proof-checks-20261019-final.md` on d03bab37 (fmt, clippy, tests; provenance fail on 2 files later fixed in the delta). P6 mutants 331, 330 killed, 1 accepted, per the commit message and `B2-proof2/survivors-20261019/report.json` (note records R3-LIVE-HEALTH as EQUIVALENT by coordinator ruling of 2026-10-19).

## 3. Closure of changes_needed

| Item | Closing fix report | Re-verification | State |
|---|---|---|---|
| C5T-01..16, C5-B1/B2/S1-S8/N* | `C5-fix` in results file (tree b865fad5; addressed list, mutants F01-F15 etc killed) | Codex R2 (`codex-r2-verify-20261013.json`), then round 3 Opus C5 | Closed to round 2; C5 round 3 then changes_needed |
| Codex R01-R12 | `B2-codex-fix` (tree 0920ca18; R01 rejected with evidence, 3 mutants M24/M25/M27 survive as call-site wiring) | `B2-round3/codex-round3.md`: approve, all closed | Closed (3 surviving mutants carried) |
| C3-R3-01..04, C5-R3-01..04, CMP3, MIG-R3-1, I3-01 | `B2-fix/R3/r3fix-report.json`, `fix2`..`fix5-report.json`, `progress.md` | opus-r3fixcheck changes_needed (R3C-01), codex-r3fixcheck changes_needed (MIG-R3-1 high); applycheck, fix2check, fix3check changes_needed; fix3 Opus approve, fix4 both approve (`coordinator-rulings-fix4check-20261018.md`), fix5 Codex approve | Closed by approvals on fix4/fix5 |
| P1, P4 etc part checks | `B2-fix/receipts.md`, `B2-fix/P*/fix-report.json` | Opus and Codex per part, fix check approve | Closed; nits carried |
| Precommit R3-LIVE-HEALTH (medium) | `survivors-20261019/report.json` (edited 10:43:59, after the 10:23 check) | none: coordinator ruling only, no re-review | **Open** |
| Carried items | work order section 11 rows (fleet timeout carry, identity-chain limit, provider/reflection, zeroisation, recovery, seam limits) | accepted limits, not reviews | Carried by decision, not closed |

## 4. Decision

decision: partial

Why not linked:
1. The only comparison (upstream similarity) review, C5-review-upstream, covers C5 alone and was run on the pre-fix tree of 2026-10-13 with no frozen hash. The fix rounds then rewrote C5 code (credentials, auth_state, legacy_auth state/rejection/endpoint, fix passes 2 to 5), so it is not an input f576e79 admitted unchanged.
2. C3 (collector cadence) and C4 (stream) have no comparison receipt at all; only correctness/spec reviews (Opus, Codex).
3. The final review of the admitted tree (precommit Codex check) ended changes_needed and was closed only by a coordinator ruling.

Units without a linking comparison receipt: C3, C4, C5 (C5 has a stale one).
Units with an independent correctness approval on a later tree: C3, C4 (round 3 plus fix passes), C5 (fix4/fix5 approvals, Codex) - correctness only, not comparison.

Open items:
- O1: no comparison review of C3 and C4; C5's is on a pre-fix tree with no hash.
- O2: R3-LIVE-HEALTH (medium) closed by ruling, no re-check; unchanged since final Codex check.
- O3: no recorded tree-hash equality between bf076937 (state-hash) and the f576e79 git tree 67993019; linkage rests on the commit message.
- O4: 3 surviving mutants M24/M25/M27 (call-site wiring) and the section 11 carried limits.

Recommendation: keep row 5 open (re-verify) until a fresh comparison review runs on the f576e79 tree for C3, C4 and C5, which also settles O2 and O3.
