# Master plan - Teslatlas Hub (and its subs)
<!-- Hub document, max 150 lines. sol-architect writes it, the orchestrator makes small edits, G approves scope. -->

## Vision
> 17 November 2026 (DEC-191, DEC-190, DEC-172): there is no beta phase. Version 1.0 is the Hub when it is fully working. The Hub runs alone: a migration from TeslaMate takes over its Tesla login and TeslaMate then stays stopped; a new user signs in with Legacy or Fleet. Where this file says "beta" or "beside TeslaMate", read it with this note.
G runs the Teslatlas Hub on G's own Mac beside TeslaMate as a working beta. The Hub uses only its own separate Tesla login; TeslaMate's token stays disabled for the Hub for the whole plan, so no token is ever used by two instances. Live collection happens only in short windows G approves in advance, each enforced in code; between windows the Hub imports read-only from TeslaMate's database. The Hub keeps encrypted backups that restore on a fresh host, and serves Home Assistant and App v7 over a frozen profile. The Hub code is the owner's own work (DEC-070): no source-project code is copied, translated or adapted, and no source-project name remains, ready for an OSS release when G decides.

## Target user
G, self-hosting on the MacBook (owner's Mac) and the macOS 13 test guest with the household car, TeslaMate still running; later other self-hosters (out of this release).

## Success criteria
- No Hub code path can import, store, load, use or refresh TeslaMate's token; tests prove refusal at import, config, CLI and runtime, and an independent review approves the guard before the first window.
- Collection windows have a hard expiry, stop automatically, never extend silently and restart correctly; each window ran only with G's advance approval and a written rollback.
- One refresh fence covers the Hub's Legacy and Fleet credentials.
- Goal 2 parts E, K, S, M, V1 and V2 are admitted into `hub` as reviewed own code, with the replaced code retired and an other-vendor review at the frozen stack commit.
- The full TeslaMate history imports with per-table row parity within the signed import ceilings; later imports are incremental; handover between import and windows loses and duplicates nothing.
- Collection inside a window passes journeys 1 and 2; idle, memory, intake and read-API targets (S2b) are met or changed by a dated G decision.
- Manual and scheduled encrypted backups run through the real user flows, keep the last good generation in every failure case, close <open security finding> and restore on a replacement host.
- Home Assistant passes its suite and floor suite on a served profile; the SDK passes protocol check, typecheck and tests; App v7 gets the frozen contract (H1) and a lab Hub serving it (H2).
- Every Independence-scope area is own code (a rewrite, an own-code check pass or a DEC-070 rule-1 exclusion); layout, provenance, strict naming and own-code markers pass on the beta commit.
- Each repository has a local gate script that passes at the beta commit.
- App v7 is accepted on G's iPhone against this Hub (App plan M05), an independent reviewer passes journeys 1, 2, 4, 5 and 6 (Hub and HA parts), and astra's release gate reads ready.

## Scope of 100 percent
Hub beta beside TeslaMate on the owner's Mac and the `<lab-vm>` guest: milestones M00 to M08 below, covering `hub` (Hub, protocol, compute, sdk-typescript, ops and docs), the Goal 2 lab programme that feeds it, the Home Assistant integration as a Hub consumer, and the workspace governance and gate scripts. 100 percent means every milestone's Definition of Done is ticked, including the external App M05 acceptance item; App implementation stays in the App plan. Tags, publishing, pushes, App Store work and VPS changes stay with G.

## Non-goals
- Replacing TeslaMate: stopping it, any use or handover of its token, continuous Hub collection, the household handover (G2-4 step 3 onward). Needs its own G decision.
- App v7 implementation (the App plan); this plan hands it H1 to H3 and checks its phone acceptance.
- Linux, Docker and Debian lanes, real Pi, journey 8, any VPS step (BACKLOG).
- MyTeslaMate, Teslemetry and Tessie modes and new Fleet polling work (BACKLOG).
- G2-7 enrichment and G2-5 items the beta does not need (BACKLOG); G2-10 stays in scope (M05).
- CI, releases, tags, binary publication, public ingress, vehicle commands, legal-file edits (owner-controlled).
- Editing frozen mirrors or retired checkouts; the `langfix/` App worktree; `teslatlas-viewer/`.

## Architecture
See ARCHITECTURE.md. Every task names its repository (`hub`, `teslatlas-home-assistant`, `workspace`); parallel work only across modules with different owners and disjoint files; contract first (M07-T01) for API, protocol, SDK and HA work. Hub code follows DEC-070 rule 1 (ARCHITECTURE.md Conventions).

## Milestones
<!-- milestones:begin -->
| id | name | weight | % | status |
|---|---|---|---|---|
| M00 | foundation | 8 | 100 | done |
| M01 | goal2-parts | 12 | 100 | done |
| M02 | token-guard | 12 | 92 | active |
| M03 | import | 11 | 50 | planned |
| M04 | collection | 15 | 71 | planned |
| M05 | independence | 5 | 33 | planned |
| M06 | backups | 10 | 89 | planned |
| M07 | clients | 6 | 100 | done |
| M08 | beta-acceptance | 9 | 8 | planned |
| M09 | takeover-onboarding | 12 | 14 | planned |
<!-- milestones:end -->

Order:
- M00 first; inside it M00-T04 repairs baseline failures before M01 admits anything. M07-T01 (workspace-only decision) may run during M00 because the App plan waits on H1.
- Waves of up to 4 writers on disjoint files (DEC-071); M02-T03 and M06-T01 may start after M01-T06; M08-T01 may start now as a draft.
- M02 before M03-T04, M04, M06 and any live window; M02-T06 approval precedes the first window; every window is a G gate.
- M03-T01 to T03 may run beside M02 on disjoint files. M07-T02 to T07 follow M07-T01 and may run beside M03 to M06 on disjoint files.
- M05 work never overlaps an open task on the same files in M02 to M04, M06 or M07.
- M08 last: T04 delivers H3 to the App plan; T07 waits for the App M05 external item.

## Top risks
1. A token used by two instances triggers a revoke. Mitigation: source credentials disabled with no enabling path (M02-T02), code-enforced windows (M02-T03), independent review before the first window, one Hub collector at a time, G gate per window.
2. V1 has failed more than one approach (rounds 5 and 7, third approach M2P-205). Mitigation: V1 is accepted (DEC-064); a second failure in plan v2 stops and goes to G.
3. Hub build and suite health are unmeasured (no slice ran cargo). Mitigation: M00-T02 and M00-T03 measure first; M00-T04 repairs before admission.
4. Gitleaks reports 35 history and 25 tree findings (`.plan/work/PLAN-v2/evidence.md:8`). Mitigation: M00-T05 triage; a real secret stops the line and goes to G.
5. Stale receipts or wrong-root checks reach 100 percent without the real build. Mitigation: repo-relative verify commands, final-commit gates and receipt re-validation (M08-T05).
6. Journey 4 needs the `<lab-vm>` guest, which waits on owner actions. Mitigation: request the owner step early in M08; flag in STATE.md.
7. Build capacity limits throughput. Mitigation: hub worktrees on disjoint files, two build slots (DEC-071 item 6), the full suite once per integration step.

## Links
STATE.md, ARCHITECTURE.md, milestones/, BACKLOG.md, DECISIONS.md, CLEANUP.md, RETRO.md. Product definition (Decisions, Targets, Journeys, Authorisations history): MASTER_PLAN Goal 2 (`docs/development/MASTER_PLAN.md`, moved to `.plan/archive/MASTER_PLAN.md` by M00-T07). App plan: `app/.plan/`. Evidence for this reset: `.plan/work/assessment-hub.md`, `.plan/work/PLAN-v2/evidence.md`.
