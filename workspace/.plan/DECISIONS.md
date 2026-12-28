# Decisions

This page is an index of the rulings that the files in this folder state, each with a link to the page that records it. The full decision log is private; ask the owner. A `DEC` number in this folder refers to that log. "G" is the owner.

## In force

| Subject | Ruling | Recorded in |
| --- | --- | --- |
| Client packages | Development of the Home Assistant integration and TypeScript client ended on 28 December 2026. The Hub retains the existing wire contracts. | [Source layout](../../docs/architecture/source-layout.md#retired-packages) |
| Order of the aims | First the Hub records with the legacy login, and that works. Then it records through Fleet Telemetry, similar to TeslaMate, for at most about 10 dollars a month (G, 24 December 2026). | [Handover](STATE.md) |
| One recorder per login | The legacy login is never used at two endpoints (G, 24 December 2026). | [Handover](STATE.md) |
| Live recorder | TeslaMate alone records and refreshes. A live switch needs G's approval. | [Release contract](roadmap-20261217.md#w02-read-only-release-contract), [plan, section 6](master-plan.md#6--decide-whether-to-switch) |
| Take-over of a sign-in | Suspended, together with the issue of collection windows to users. The program can do it, and it is tested with stand-ins only. Its use on a real login waits for G. | [Release contract](roadmap-20261217.md#w02-read-only-release-contract) |
| Vehicle commands | None are sent. | [Release contract](roadmap-20261217.md#w02-read-only-release-contract), [security](../SECURITY.md) |
| Own code | No TeslaMate source is opened, copied, translated or adapted (`DEC-070`, rule 1). | [M05](milestones/M05-independence.md), [conventions of 1 December](archive/architecture-2026-12-01-v2.md), [AGENTS.md](../AGENTS.md) |
| Order of work | Linux first, then the Mac package of the same core. | [Linux-first core](roadmap-20261217.md#linux-first-core-active-from-7-december-2026) |
| Priority within Linux | Memory and disk space first. CPU is secondary. | [Plan, section 1](master-plan.md#1--ram-and-disk-first) |
| Retained space | At most about 1.5 times the source (`DEC-250`). | [Plan, section 1](master-plan.md#1--ram-and-disk-first) |
| Review | One independent review for each substantive integrated change. | [Delivery and authority](roadmap-20261217.md#delivery-and-authority) |
| No beta phase | Version 1.0 is the fully working Hub (`DEC-191`). Broken drives in TeslaMate are kept, and the import must work with them. | [M08](milestones/M08-beta-acceptance.md), [M03](milestones/M03-import.md) |
| Legal changelog line | Approved (`DEC-158`). It is added after the own-code check passes. | [M05](milestones/M05-independence.md) |

### Reserved for G

An agent prepares these and stops. Nothing here grants them.

- A live recorder switch, live collection and retirement of the old recorder.
- Signing, spending, credentials, tags, public Linux packages and images, the Mac publication and the App Store release.
- Live changes, visible design changes, and sittings with the car or the phone.
- Legal text and disclosure.

The sources are the [distribution holds](roadmap-20261217.md#evidence-that-must-survive-the-freeze) and [delivery and authority](roadmap-20261217.md#delivery-and-authority).

### Open holds

| Hold | Recorded in |
| --- | --- |
| W01, the witnessed drive on the source recorder, until G settles its premise. | [Evidence that must survive the freeze](roadmap-20261217.md#evidence-that-must-survive-the-freeze) |
| The collection and take-over work of M02, M04 and M09. | [Reconciliation](release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules) |

This list may not be complete. Ask G before relying on it.

## No longer in force

| Decision | It said | Now |
| --- | --- | --- |
| `DEC-172` | The Hub takes over TeslaMate's sign-in when a user migrates ([M09](milestones/M09-takeover-onboarding.md)). | Suspended by the December contract. |
| `DEC-191`, the part about running alone | The Hub runs alone, and TeslaMate stays stopped after a migration ([v2 plan](archive/master-plan-2026-12-01-v2.md)). | Replaced by the December contract: TeslaMate records alone. |
| `DEC-246`, the part about the command line | The command line sends vehicle actions ([M08-T37](milestones/M08-beta-acceptance.md)). | Replaced by the December contract: no vehicle action is sent. |

## 2 December 2026 · December roadmap adoption

G adopted the December roadmap and its work items W01 to W19. Its contract is the [W02 release contract](roadmap-20261217.md#w02-read-only-release-contract): a read-only Hub beside a recorder that alone collects and refreshes.

## 7 December 2026 · Linux-first core

G: "I want a fully working version done for Linux first, this will be our core." The [seven conditions](roadmap-20261217.md#linux-first-core-active-from-7-december-2026) define done.

## 24 December 2026 · Order of the aims, one recorder per login

G set the order of the aims for the Hub:

1. The Hub records with the legacy login, and that works.
2. After that, the Hub records through Fleet Telemetry, with collection similar to TeslaMate, for at most about 10 dollars a month.

G also ruled that the legacy login is never used at two endpoints. Fleet Telemetry has its own login and may run beside it.

This replaces no earlier ruling. TeslaMate stays the only live recorder, and a take-over of a real login still waits for G.

## Adding a decision

Add a dated heading at the end of this page: what was decided, by whom, and what it replaces. Correct the tables above in the same change, and mark a replaced decision instead of removing it. Progress and test results go into the [handover](STATE.md). This page is public, so it follows the privacy rules in [AGENTS.md](../AGENTS.md).
