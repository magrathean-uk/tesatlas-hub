# Tesatlas handover · 25 December 2026

**Keep TeslaMate as the only live recorder until G approves a switch.** On 24 December G set the order of the aims:

1. The Hub records with the legacy login, and that works.
2. After that, the Hub records through Fleet Telemetry, with collection similar to TeslaMate, for at most about 10 dollars a month.
3. The legacy login is never used at two endpoints.

RAM and disk space come before CPU. Preserve the observation rate and account for every saved or missed point. The [release sequence](roadmap-20261217.md) of 17 December is headed “paused”. This page and the plan are newer. See the [plan](master-plan.md), the [results of 25 December](linux-recorder-20261225.md), the [results of 21 December](linux-recorder-20261220.md), the [original measurements](recorder-benchmark-20261220.md) and the [product contract](ARCHITECTURE.md).

## Which checkout to use

Change the Hub in this repository, whose root is two levels above this file, and the App in its own private repository. Verify the Git root, pending edits, revision and product instructions. Keep local Linux work separate from the maintained main branches. Rows two to five are the revisions of the 21 December evaluation, kept to read its results.

| Repository | Revision | Meaning |
| --- | --- | --- |
| This folder | The current commit of this repository | Moved here on 23 December with `47a47458`. The former private repository and its branches are no longer the place to change it |
| [Hub](https://github.com/magrathean-uk/tesatlas-hub/commit/8c078e8ab4eba3f3508b5e2cae192591235d90ef) | `8c078e8ab4eba3f3508b5e2cae192591235d90ef` | Maintained main, extracted amd64 package build 2475 used for the comparison |
| Hub Linux candidate | `6500f914137c44a8a1118f8ad9e8f21447f64710` | [Pushed development branch](https://github.com/magrathean-uk/tesatlas-hub/tree/dev/linux-recorder-dec21), lab package 2509 |
| Hub storage candidate | `b424e16c74ee8f98d583232920ac0563853cc146` | [Separate development branch](https://github.com/magrathean-uk/tesatlas-hub/tree/dev/linux-storage-dec21), [index change](linux-recorder-20261220.md#storage-follow-up-after-2509) awaiting package measurements |
| Hub follow-up work | `80686d93a825325e0c28013d04d66fcefd62390e` and `86d28edf46c06aac676fd688350fa31a01dcbfdf` | Continue from the storage candidate. The [joined branch](https://github.com/magrathean-uk/tesatlas-hub/tree/local/recorder-joined-20261221-2100) adds earlier removal of displaced and expired packs, a shorter path for same-size corrections and a diagnostic wake change that is not for integration yet. The [tail branch](https://github.com/magrathean-uk/tesatlas-hub/tree/local/recorder-tail-20261221-1500) leaves out the wake change and keeps the clean-up moving past a refused receipt. This folder holds no package measurements of them |
| **Hub main, start here** | The current commit of main, `ae6f9c68` or later | The join of 24 December (`bc47b600`, #406) and always-on recording made ready for a real car (`ae6f9c68`, #407). It replaces the four Hub rows above as the base for all work. The wake change of `80686d93` is not in it. Measured in part: see the [results of 25 December](linux-recorder-20261225.md) |
| [App](https://github.com/magrathean-uk/tesatlas/commit/383e368e1c05f719609f71bda0e200c6d0c91006) | `383e368e1c05f719609f71bda0e200c6d0c91006` | Maintained main. Includes local recovery when the saved source is missing |
| App recovery bundle | `54d96a47616feefdc495638ab81c3dfbfe60de88` | 28 further commits kept privately. In the [paired fixture](linux-recorder-20261220.md#two-car-history-and-the-app-reader) only this revision read a fresh 2509 history through sync profile 1.9. Combined Swift validation outstanding |
| Older nested `hub/` and `app/` clones | `9328fc1301c8c00f2480670f540b91f0785f29f1` and `29cfcd6f0ec3251608f7b2fdda84c2ccaabbdc07` | Historical, not part of this repository. Do not work in them. Preserve their local material |

A [private snapshot of the programme](https://github.com/magrathean-uk/tesatlas/tree/programme/linux-recorder-dec21/programme) sits alongside the App on a separate branch. Keep the programme master and its complete local bundle separate from the filtered copy.

The private state directory holds `passover-2026-12-20.md`, `wind-down-20261220/README.md`, `runs/eval-20261220/README.md` and `runs/linux-20261220-1856/README.md`. It is not part of this repository; ask the owner. Leave the recovery bundle and its checksums intact: the App row above depends on them. The 19 December passover predates the decisions and merges below.

## Installed systems

This page does not record what is installed. The state of any installation or trial is private: ask the owner before an upgrade, a clean-up or a new trial.

## Open holds

See the [open holds](DECISIONS.md#open-holds) and ask G which still apply.

## What changed

- On 28 December 2026 the Home Assistant and TypeScript packages left active development. Revision `4cc4526161d5fbb8110233f03228bc3afd98846e` contains both. The [source layout](../../docs/architecture/source-layout.md#retired-packages) records the retirement. Continue to check the Hub and protocol against the published profiles.
- The Linux branch reduces working space during import, handles low disk space during recording and improves capture of moving positions and charging details. Its release packages and PostgreSQL work are synthetic laboratory evidence. No changes were deployed.
- Hub #270 landed six additive correction profiles. Earlier published bytes remain pinned. The final change on main also lets source and legal metadata run independently of installed configuration.
- App #1393 completed local recovery under the existing checks. #1405 has an isolated proof hook in the saved work. Keep it outside shipping builds.
- The 20 December GitHub review recorded zero open Hub issues and eight App issues. Closed issues do not establish that an installed release can replace the recorder. Production services and devices were outside this evaluation.

## Work that remains

1. **Linux recorder.** Start from current main. Use the [live work order](master-plan.md). The [Linux engineering gate](master-plan.md#linux-engineering-gate) lists what must hold before the App work starts. Confirm complete delivery of closed sessions, restore and rollback with the same installed package. Test sustained recording at realistic household scale. Track RAM and storage before CPU. Compare native and imported records separately.
2. **App #1503.** The [paired fixture](linux-recorder-20261220.md#two-car-history-and-the-app-reader) traced point 1303 to open drive 1102. The 2171 history retained it standalone. A fresh 2509 import excluded it until close. Both cars then had exact links on both App revisions. On a fresh 2509 history App main was refused at 1.8 and fell back to 1.5, while the saved revision used 1.9. Bring the saved commits to App main first. Then prove the installed upgrade on one continuing pairing and compare with the direct reader.
3. **App and release holds.** #1501 covers upgrade and purchase recovery, #1521 intermittent iPad search focus, #1508 physical route rendering, #1405 proof isolation and #1504 the final archive and device evidence. #21 and #866 remain owner tasks. Keep the shipping direct reader available.
4. **App onboarding fixture.** Its drive leaves the 30-day window on **8 January 2027** ([backlog](BACKLOG.md), [release checks](release-reconciliation-20261215.md#programme-decisions-and-earlier-schedules)). Make fixture dates relative.
5. **Own-code check, then the legal line.** The [open list](work/PLAN-AUDIT/open.md) names one pass of the independent check (M05-T03), of 10 November. Repeat it on the release commit, then add the line that G approved in `DEC-158` to the Hub's `docs/legal/changelog.md`, in that order.
6. **The two last release gates.** Their issues were in the former private repository. The conditions in this folder are:
   - **W1, all seven advantages.** On the same data, network, hardware and cache state, the Hub beats the direct reader on each of the seven measures in [section 5 of the plan](master-plan.md#5--prove-the-reader-and-the-seven-existing-wins). It follows #1503 and #1501.
   - **W2, release readiness.** An independent operator installs from the public instructions, and the installed files, a tested recovery, the [distribution holds](roadmap-20261217.md#evidence-that-must-survive-the-freeze) and the support evidence are on record. It follows W1, #1504 and Hub #309. It closes the evidence and authorises nothing.

## Earlier evidence

The 17 December handover, with the old branches, tests, failures and older handovers, is private. The [release sequence](roadmap-20261217.md), [review](release-review-20261215.md) and [reconciliation](release-reconciliation-20261215.md) preserve release obligations. Treat historical instructions and authority as dated records.
