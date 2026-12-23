# Beat TeslaMate on Linux

**21 December 2026 · Engineering plan.** Keep TeslaMate recording. Use the [Linux development results](linux-recorder-20261220.md) with the [original benchmark](recorder-benchmark-20261220.md). The [handover](STATE.md) identifies the working repositories, tested revisions and saved App work.

A replacement must keep at least the same observations, show gaps honestly, recover cleanly and cost less to run. Judge each dimension separately. No amount of RAM saved compensates for a lost trip. The following work order supersedes dated schedules. Keep the [product contract](ARCHITECTURE.md), [decisions](DECISIONS.md), [release checks](release-reconciliation-20261215.md) and [reserved decisions](archive/MASTER_PLAN.md#authorisations).

## 1 · RAM and disk first

G’s priority remains RAM and disk space. Account for temporary files and deleted files still held open. Protect the existing recorder memory advantage. Compare the same inputs and validate saved data before deciding whether a reduction is useful.

| Priority | What to compare | Evidence to advance |
| --- | --- | --- |
| Recorder RAM | Same packaged build, car events, limits and service boundary. Count the database. Compare mixed use, parked, sleep, driving, AC, DC, faults and two cars. | Beat TeslaMate on median and p95 proportional set size. A 20% margin is a proposed goal. Count anonymous memory, shared memory and total charged memory. Check after overnight use, under pressure, on restart and during compaction. |
| Import RAM | Use the same source, stage limits and temporary filesystem. Repeat with RAM-backed and disk-backed temporary storage. | Trace the shared memory peak during the second import. Check temporary copies made when replacing the old packs. Measure memory pressure stall time and changes in the cumulative limit and OOM counters. No OOM kill or hidden spill. Verify safe early refusal when the working set cannot fit. Separate reclaimable file cache from anonymous memory and shared memory. |
| Working space | Reproduce the 22.50 GB initial and 23.93 GB repeated peaks. Count old data, temporary files, open deleted files, WAL, packs and kept archives. Record required free space before each operation. | Lower both peaks. Check first import, repeated import, normal append, interrupted migration, cleanup and handback individually. Preserve the previous good copy and the 32 MiB emergency recording reserve. No saving by moving bytes off the meter or raising memory demand. |
| Retained space | Measure the whole data directory including `data/imports` and open deleted files before and after shutdown and again after retention expiry. Include native growth, indexes, reusable pages, packs and backups. | Meet DEC-250’s approximate 1.5× source limit for retained history and work towards less than the source. Compare native growth on identical long traces before judging the smaller initial store. |

**Import follow-up.** Build 2509 reduced the large unchanged repeat peak from 23.93 to 14.48 GB with either temporary filesystem. On RAM the Hub shared-memory peak fell from 2,556 to 2.1 MiB. Cache-inclusive usage still reached the 3 GiB cap. The working copy still dominates import space. Look at its per-table cost, indexes and coexistence with the predecessor, staging and committed files. Keep the independent archive restore, digest and crash checks. Do not use an unchanged repeat to judge changed-source cost.

**Storage baseline.** The [restart and downgrade check](linux-recorder-20261220.md#restart-and-downgrade-on-linux) saved 2.96 MiB on a fresh synthetic catalogue. A populated predecessor retained its original index. Carry both cases into the next package run. Measure peak WAL, occupied pages, physical files and the bytes held across restart. Keep the same inputs and data checks as 2509.

**Next implementation.** Reduce [pack growth over repeated drives and charges](linux-recorder-20261220.md#six-hours-of-repeated-drives-and-charges). Build 2509 finished 60 cycles at 165.76 MiB against 72.43 MiB for TeslaMate. In the final half, packs alone grew by 1.63 MiB per cycle. Determine how much is live, held for return, retired, pending or genuinely unreferenced. Reproduce with one returning reader and one offline reader. Preserve packs under lease, previous checkpoints, rollback, repair, hashes and the 32 MiB reserve. Verify the same encrypted restore and compare live and stopped bytes. Test a full-volume refusal before considering any compaction change.

**Corrected history.** Recheck the [early correction](linux-recorder-20261220.md#a-correction-to-an-early-drive-and-price). A change to two records cost 23.75 GB of working space on 2509. The additional 506 unreferenced objects match the increase in stopped size before cleanup within the other savings. Trace their creation and safe lifetime. Do not accelerate retirement of a reader's last valid view.

**Next capture checks.** Repeat the overnight test after identifying the failed TeslaMate subscription in the fixture. Bound the 1,344 vehicle-list calls during simulated sleep while retaining prompt wake detection. Review the first five scheduled points after waking, the one-minute TLS outage and the three frames around forced termination. Continue equivalent multi-day trials before live use.

**Comparison rule.** For decisions on normal use, rotate at least six matched trials per workload with only one lab recorder at a time. Keep raw runs, median, p95, worst case, spread, omissions and any throttling. Mark small or noisy results inconclusive. Compare complete service stacks before sizing a VPS. Label short diagnostic runs separately from complete imports.

## 2 · Match or improve what is saved

| Test | Evidence to advance |
| --- | --- |
| Awake, asleep, parked and waking straight into motion | At every start offset, compare the offered timeline, delivered records, durable records and published points. Check drive boundaries, first and last point, maximum silence, distance, timing, odometer, speed, power, state of charge and coordinates. Count missed starts even when no socket opened. |
| Rich snapshots | Follow distinct temperature, climate, tyre, battery and range changes at 1 and 4 Hz. Count fresh readings separately from carried values. At least match TeslaMate’s coverage and freshness. Measure request cost, sleep disruption, retry and rate limiting. Keep the short-drive improvement. |
| Charges | Match or improve active cadence, added and grid energy errors, sample gaps, starts, stops and cost. Include short sessions, taper, AC phases, rapid DC, cable stays connected, consecutive sessions, resets, unknowns and an overnight charge. Verify independent truth for both energy quantities. |
| Failure and load | Reconcile duplicates, reordered events, outages, late replies, backoff, restart, forced kill, long writer stall and full disk. Keep the fallback readings. Beat the measured stream return times across short, 15, 30 and 60 second breaks. Also compare longest silence including fallback readings. Recover each committed record exactly once, surface anything unavailable and bound delay. Include loss of the stream alone, repeated timeout responses that take a car offline and partial field updates. Repeat with two cars, overlapping sessions and a full overnight soak. |

Use both a common sequence of delivered events and the products’ own scheduling against the same car model. Keep a ledger for every scheduled, offered, committed and published value. Require zero unexplained lost, duplicated, cross-car or corrupt records. Keep denied or retired vehicles out. Verify native recording without a phone, a source database or another logger. A synthetic overnight pass is one prerequisite for a live trial.

## 3 · Prove installation, history and recovery

- Verify the exact amd64 Debian package on a clean Linux host under the documented service account. Repeat for the container and arm64. Label emulation. Check loopback defaults, private pairing, restart, reboot, health, readiness, freshness and upgrade from the prior package.
- Import read-only from the supported PostgreSQL schema with the restricted role. Check selected cars and exclusion, verified TLS and private-network setup. Reconcile complete and open records, nulls, addresses, prices, raw samples and route values through SQL, API and downloaded packs. Check incremental refresh, interruption, retry and advancing sources. Preserve the last published view.
- Measure retained and temporary disk separately at household scale, including old and new generations, packs, reserve, WAL and backup. Retain DEC-250’s approximate 1.5× source ceiling and aim below the source. Check free space before and during work. Test refusal safely on a quota. Trace the two large staging files during publication and unchanged re-import. Track native positions and sync mutations through compaction, client catch-up and backup. Reduce their overlap while preserving crash recovery, rollback and the last available history. Test the retired lineage before expiry, after the extra deletion grace period and under a slow download. Check actual files, pins, active hashes and client bytes on forced repeats and normal refreshes. Test a growing database on both sides of the 250,000-row refresh threshold and measure local view, route and paired readiness separately.
- Restore a verified encrypted off-host copy to a separate target. Match IDs, counts, values, schema and configuration. Practise both directions of sole ownership and handback with an open session. Roll back a matching binary, data **and** configuration together. Never force an old binary onto upgraded data.

## 4 · CPU after memory, space and capture

Track CPU and one-second p95 in every comparison. Investigate regressions that increase hosting cost, throttle the service, delay updates or lose readings. Lower CPU use than TeslaMate is still desirable. It is a secondary target.

The Linux configured-car lookup now uses a bounded reader and checks the current database identity. Keep the [original profile](recorder-benchmark-20261220.md#cpu-follow-up) as the control. Measure remaining work per committed record and per vehicle read. Preserve fresh committed settings, retirement, revocation, cancellation, admission and writer progress.

## 5 · Prove the reader and the seven existing wins

After the Linux engineering gate, resolve App #1503 on the maintained pair. Use the [paired fixture results](linux-recorder-20261220.md#two-car-history-and-the-app-reader) for both cars and protocol fallback. Repeat with an installed pair, preserving the real pairing and mirror across cancellation, resume and an unchanged upgrade. Compare with the direct path. Carry forward [all App and release obligations](roadmap-20261217.md#sequence-and-exit-criteria), including M04, purchase recovery and physical evidence. Keep 6.5.1 direct-only.

On identical complete data and equivalent devices, network and caches, beat the direct reader on **each** of first usable screen, full history time, transferred bytes, update latency including routes, returning after hours, interruption and resume, and load on the recorder. Require usable within 30 seconds, throughput near measured link speed and under 10 MB on an unchanged upgrade. Investigate trends regressing over 20%. Reconcile the missing 9 December section 4 targets before sign-off. A recorder benchmark cannot close these reader checks.

## 6 · Decide whether to switch

Start with the [16 December consumer inventory](roadmap-20261217.md). Identify the outstanding SQL client and confirm which dashboards and exports are in use. Match or explicitly retire every dependency. Replay the API responses and SQL queries those consumers need. Check broker topics, changed and retained values, reconnects and units. Compare geofences, addresses, charge prices and route exports. Repeat the historical sample check of 100 completed drives with both addresses and 100 charges with 100 addresses, 100 grid values, 99 added values and 86 prices. Preserve missing values. Rehearse capacity, restore, an exclusive switch and reversal before requesting G’s approval.

One live recorder and one owner of refresh at a time. No competing streams. The proposed minimum after separate approval remains seven consecutive healthy days, ten drives, three charges including overnight and a restart. Extend until representative faults and use are covered. Reconcile with independent trip and charging evidence. Stop for an unexplained gap, data mix, unsafe recovery or broken dependency. Keep a recoverable fallback for at least 30 days by default. G separately decides permanent retirement, distribution, device work and release. No trial proves perfect future capture.

## Product input for the next roadmap review

Keep the [dated research](roadmap-20261217.md#product-input-for-the-next-roadmap-review) and [backlog](BACKLOG.md) outside this sequence. Preserve parked and retired components.

### Future data portability

Preserve the [original portability requirements](roadmap-20261217.md#future-data-portability). Write-back, new sources, new clients, dashboards and commerce stay outside the recorder task.
