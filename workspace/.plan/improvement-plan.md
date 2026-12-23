> **15 December 2026 · Measurement record.** Retain the I1–I12 metrics. The [plan](master-plan.md) and [dispositions](release-reconciliation-20261215.md) replace the execution schedule below. No jobs or automation are authorised by this record.
>
> **This folder holds no read-out, so do not count a target as met.** Two items have merged work in this repository: I9, a replay corpus in `tests/fixtures/replay` (`963a40ba`), and the cause of I11, an upgrade that rebuilt the history (`083dcbf6`). For every item, the baselines of 9 December are the last values given here. A later review starts with new baselines.

# Continual improvement plan (9 December 2026)

Lead review of one delivery day (fast first sync, pairing QR, Sentry, Hub live updates), in the ITIL continual-improvement shape: where we are (measured), where we want to be, what we change, how we know. Every rule here names its metric, baseline, target, read-out date and the tool that enforces it (`~/AGENTS.md`, rules about rules). Read-out for all items: **16 December 2026**.

## Where we are (9 December, measured from run-job receipts and git)
- 49 worker runs (agent jobs), 37 hours of agent run time. 40 finished clean; **7 hit their time cap (14 %)**, three of them on one Hub slice; 1 launch refused after 15 minutes in the queue; 1 died on a usage limit.
- **4 integration breaks by the lead**: two Hostman runs from the wrong directory, one merge that dropped a closing brace (caught before push), one brief that told a worker to call plain `op` (57 1Password prompts for G).
- **3 pushes to main turned a gate red**: name-policy after the Sentry merge, the direct-distribution check after the pairing-QR merge, source rules and the core inputs list after the fast-sync merge. Each was found later by a reviewer or the next merge.
- **About 6 known red items on main** hide new failures: `HubSyncCoordinatorTests.clearAllCancelsAndJoinsASuspendedPullToRefresh`, two `HubOnboardingUITests`, `lint-localizations.py` (two keys), `check-repo-hygiene.py` (ledger and links), Hub `importer.rs` over the 3,000-line layout limit, Hub collector load-timing flakes.
- **1 feature reported done but inert**: the bundle client shipped without its production wiring; only the batch review found it.
- **Resource leaks**: a dead worker's simulator held about 28 GB and stopped all admissions; DerivedData and Hostman scratch directories left behind; one deregistered worktree directory left on disk.
- **Requirements arrived in three steps** (in the app within 30 s, then link speed, then beat TeslaMate). The measurable targets now exist (`hub-vs-tm/result.md` section 4) but nothing runs them on a schedule.
- **Reviews**: every Tier A review today was Claude reviewing Claude (Codex out of quota until 10 December 07:38 GMT): 0 of 6 Tier A merges had an other-family review.
- **Monitoring**: the VPS Hub is not opted in to Sentry; nothing shows whether the recorder is still recording (only whether it answers); a Hub upgrade silently started a 3-hour rebuild that forces every phone to download 164 MB again.

## Where we want to be (targets, read out 16 December)
| # | Problem | Metric | Baseline 9 Dec | Target | Enforcing tool |
|---|---|---|---|---|---|
| I1 | Workers run out of time | cap hits / agent runs | 7 / 49 (14 %) | under 5 % | `scripts/dev/job-health.sh` (new): counts `exit=124` in run-job receipts per day |
| I2 | Gates turn red after a push | pushes that turned a gate red | 3 | 0 | `scripts/dev/merge-gate.sh app|hub` (new): the full static gate set plus the Rust checks, run locally, compared with a baseline of known-red items; the integrator pushes only on its green |
| I3 | Known-red items on main | red gates and tests on App and Hub main | about 6 | 0 (fixed or quarantined with a backlog row) | `merge-gate.sh` baseline file shrinks to empty |
| I4 | Done but not wired | features found inert at review | 1 | 0 | brief template: acceptance runs on the production code path, never on a scratch patch; reviewer checklist line |
| I5 | Leaked simulators and scratch | booted simulators with no live job at a lead wake | 1 (28 GB) | 0 | `scripts/dev/job-health.sh --leaks`: booted simulators, worktrees and DerivedData with no live run-job owner |
| I6 | Lead integration errors | lead mistakes caught after the act | 4 | under 1 a day | `merge-gate.sh` does merges and Hostman runs from the right tree; briefs pass `scripts/dev/brief-lint.sh` (new: no plain `op`, size class matches Xcode/Hostman use, commit-every-20-minutes line present) |
| I7 | Service targets not watched | days without a scorecard run | all | 0 | nightly `timed-sync-check` against the VPS Hub plus the TeslaMate-direct probe, appended to `~/dev/records/teslatlas-service/scorecard.tsv`; a regression over 20 % is a problem record. Not running: the measured server was retired and the scorecard script was removed |
| I8 | Recorder failure looks healthy | recorder freshness shown | no | Hub `/readyz` and App data status show "recorder last wrote at HH:MM"; stale over 2 h is an event | Hub test plus App UI test |
| I9 | No safety net for recorder changes | golden replay scenarios | 0 | 10 (normal day, outage replay, rewritten drives, renumbered ids, deleted drive, schema with raw table and provenance, manual trip, 192-day broken drive, open drive, two cars) | Hostman suite: recorder fixture in, Hub read model and App mirror digests out |
| I10 | Same-family reviews | Tier A merges with an other-family review | 0 / 6 | all, including a catch-up review of today's six | Codex review queue after the 10 December reset |
| I11 | Hub upgrade forces full re-download | phone bytes after a Hub upgrade with no new data | 164 MB | under 10 MB | stable chunks (H5) on by default once the App reads them; deploy runbook predicts rebuilds |
| I12 | 1Password prompts caused by agents | prompts per day | 57 | 0 | `dev-tripwire` refuses plain `op`; `brief-lint.sh` |

## What we change (in order)
1. **Tonight (lead, mechanical):** write `job-health.sh` and `merge-gate.sh` with today's known-red baseline; from now the integrator merges and pushes only through `merge-gate.sh`. Start `brief-lint.sh` with the three checks above.
2. **Tonight (workers, one each):** green-main slices for App and Hub (fix or quarantine every known-red item with a backlog row); finish the live-updates integration through `merge-gate.sh`.
3. **10 December after the Codex reset:** other-family review of the Tier A merges of 9 December (Hub bundle, pairing QR, fast first sync, apply fix, Sentry) and of the live-updates batch before it merges.
4. **This week:** nightly scorecard (I7), recorder freshness (I8), golden replay corpus (I9), stable chunks on by default with the App reader (I11).
5. **Problem management:** any item that repeats twice gets a problem record in `.plan/BACKLOG.md` with cause, workaround and fix owner; caps and leaks are reviewed at every lead wake from `job-health.sh`, not by reading logs.

## Practices this maps to
- Service level management: the scorecard targets are the Hub's SLOs; I7 measures them nightly.
- Monitoring and event management: I8, Sentry on the VPS Hub (needs G's yes: it is a live system), stale-recorder and long-rebuild events.
- Change enablement and release management: I2, I3, I4, I11; the deploy runbook states the rebuild a release starts and how long the old head stays served.
- Problem management: I1, I5, I6 with the repeat rule above.
- Knowledge management: `.plan/STATE.md` and `DECISIONS.md` stay the record; this file is read out on 16 December and either closed or carried with new baselines.
