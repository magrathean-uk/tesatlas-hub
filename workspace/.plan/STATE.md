# Tesatlas handover · 21 December 2026

**Keep TeslaMate as the only live recorder.** Start with RAM and disk space. CPU is secondary. Preserve the observation rate and account for every saved or missed point. See the [plan](master-plan.md), [current results](linux-recorder-20261220.md), [original measurements](recorder-benchmark-20261220.md) and [product contract](ARCHITECTURE.md).

## Which checkout to use

The maintained repositories sit alongside this parent. Verify each Git root, pending edits, revision and product instructions. Keep local Linux work separate from the maintained main branches.

| Repository | Revision | Meaning |
| --- | --- | --- |
| Tesatlas workspace | `f5cc636eb7d90a4ab4eb93dcbff2d35045efbbec` | Parent before this documentation update |
| [Hub](https://github.com/magrathean-uk/tesatlas-hub/commit/8c078e8ab4eba3f3508b5e2cae192591235d90ef) | `8c078e8ab4eba3f3508b5e2cae192591235d90ef` | Maintained main, extracted amd64 package build 2475 used for the comparison |
| Hub Linux candidate | `6500f914137c44a8a1118f8ad9e8f21447f64710` | [Pushed development branch](https://github.com/magrathean-uk/tesatlas-hub/tree/dev/linux-recorder-dec21), lab package 2509 |
| Hub storage candidate | `b424e16c74ee8f98d583232920ac0563853cc146` | [Separate development branch](https://github.com/magrathean-uk/tesatlas-hub/tree/dev/linux-storage-dec21), [index change](linux-recorder-20261220.md#storage-follow-up-after-2509) awaiting package measurements |
| [App](https://github.com/magrathean-uk/tesatlas/commit/383e368e1c05f719609f71bda0e200c6d0c91006) | `383e368e1c05f719609f71bda0e200c6d0c91006` | Maintained main. Includes local recovery when the saved source is missing |
| App recovery bundle | `54d96a47616feefdc495638ab81c3dfbfe60de88` | 28 further commits kept privately. Combined Swift validation outstanding |
| Nested Hub and App | `9328fc1301c8c00f2480670f540b91f0785f29f1` and `29cfcd6f0ec3251608f7b2fdda84c2ccaabbdc07` | Historical independent checkouts. Preserve their local material |

A [private snapshot of the programme](https://github.com/magrathean-uk/tesatlas/tree/programme/linux-recorder-dec21/programme) sits alongside the App on a separate branch. Keep the programme master and its complete local bundle separate from the filtered copy.

The private state directory holds `passover-2026-12-20.md`, `wind-down-20261220/README.md`, `runs/eval-20261220/README.md` and `runs/linux-20261220-1856/README.md`. Leave the recovery bundle and its checksums intact. The 19 December passover predates the decisions and merges below.

## What changed

- The Linux branch reduces working space during import, handles low disk space during recording and improves capture of moving positions and charging details. Its release packages and PostgreSQL work are synthetic laboratory evidence. No changes were deployed.
- Hub #270 landed six additive correction profiles. Earlier published bytes remain pinned. The final change on main also lets source and legal metadata run independently of installed configuration.
- App #1393 completed local recovery under the existing checks. #1405 has an isolated proof hook in the saved work. Keep it outside shipping builds.
- The 20 December GitHub review recorded zero open Hub issues and eight App issues. Closed issues do not establish that an installed release can replace the recorder. Production services and devices were outside this evaluation.

## Work that remains

1. **Linux recorder.** Use the [live work order](master-plan.md). Confirm complete delivery of closed sessions, restore and rollback with the same installed package. Test sustained recording at realistic household scale. Track RAM and storage before CPU. Compare native and imported records separately.
2. **App #1503.** The [paired fixture](linux-recorder-20261220.md#two-car-history-and-the-app-reader) traced point 1303 to open drive 1102. The 2171 history retained it standalone. A fresh 2509 import excluded it until close. Both cars then had exact links on both App revisions. Prove the installed upgrade on one continuing pairing and compare with the direct reader.
3. **App and release holds.** #1501 covers upgrade and purchase recovery, #1521 intermittent iPad search focus, #1508 physical route rendering, #1405 proof isolation and #1504 the final archive and device evidence. #21 and #866 remain owner tasks. Keep the shipping direct reader available.

## Earlier evidence

The [17 December handover](handover-20261217.md) retains the old branches, tests, failures and older handovers. The [previous roadmap](roadmap-20261217.md), [review](release-review-20261215.md) and [reconciliation](release-reconciliation-20261215.md) preserve release obligations. Treat historical instructions and authority as dated records.
