# Linux Hub against TeslaMate · 20 December 2026

**Keep TeslaMate live.** The 20 December reference Hub used **54.4 MiB against 288.5 MiB** in isolated mixed use and closed all six abrupt short trips against TeslaMate’s one. A repeat import of a 2.55 GB source reached 23.93 GB. These are baseline measurements. See the [subsequent Linux results](linux-recorder-20261220.md) for the changes to import space, native recording, sampling and recovery. The [plan](master-plan.md) keeps the reader and cutover checks open.

## What ran

- [Hub 2026.36.2](https://github.com/magrathean-uk/tesatlas-hub/tree/8c078e8ab4eba3f3508b5e2cae192591235d90ef), build 2475. Release executable extracted from the amd64 Debian package. Embedded SQLite. Direct Owner collection in [always-on mode](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/runtime/config/collection_mode.rs#L54-L80).
- [TeslaMate v4.5.0](https://github.com/teslamate-org/teslamate/releases/tag/v4.5.0), source `83652a68`. Official linux/amd64 image release with two BEAM schedulers, its 108 migrations and a fresh PostgreSQL 18.7 cluster. No Grafana, MQTT broker or paid services. No successful external enrichment on either side.
- Ubuntu 24.04.3 on KVM, AMD EPYC Rome. Two pinned logical CPUs per pair, a combined 1.5-core cap, 3 GiB memory cap and no swap. One synthetic car, HTTPS and WebSocket on loopback, no production access. Each pair ran sequentially in fresh namespaces. The clients chose their polls and subscriptions.
- Mixed run after warm-up, 60 seconds parked, 90 driving at 4 Hz, 45 parked, 120 on 11 kW AC and 50 parked. One parked frame per second while subscribed. A denser control offers 4 Hz throughout. Six mixed pairs switched running order. Other lanes used different CPU pairs on the shared worker. Six further mixed pairs and six asleep pairs ran with all other lab recorders and databases stopped.

There were **141 timed runs** covering **59 matched pairs** and **23 settings experiments**, plus 12 recorder crashes, separate CPU profiles and migration tests. A fresh build reproduced the recorded Debian package, binary and legal manifest byte for byte. A second download reproduced the TeslaMate image manifest.

## Recorder cost

**Hub / TeslaMate**, including each database and excluding the simulator and observer. 100% CPU means one logical core. Proportional set size (PSS) divides shared resident pages between users. We report medians across runs of mean CPU, median PSS and each run’s 95th percentile of one-second samples. Reads include lists, probes and full snapshots.

| Workload | Pairs | PSS MiB | PSS p95 MiB | Mean CPU % | CPU p95 % | API reads |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mixed, isolated | 6 | 54.4 / 288.5 | 63.4 / 292.8 | 3.99 / 0.84 | 5.59 / 2.44 | 31 / 18 |
| Asleep 180 s, isolated | 6 | 47.3 / 277.5 | 47.3 / 277.7 | 0.94 / 0.38 | 1.97 / 0.63 | 89 / 6 |
| Driving phase, isolated | 6 | 50.2 / 286.2 | 50.3 / 286.7 | 4.02 / 2.09 | 5.08 / 3.30 | 2 / 6 |
| AC phase, isolated | 6 | 58.5 / 289.1 | 58.6 / 290.8 | 3.94 / 0.35 | 5.31 / 1.01 | 13 / 6 |
| Mixed, parallel lab | 6 | 33.9 / 274.3 | 43.8 / 277.6 | 4.03 / 0.90 | 5.66 / 2.59 | 31 / 18 |
| Asleep 180 s, parallel lab | 4 | 27.9 / 270.3 | 30.3 / 274.4 | 0.91 / 0.41 | 1.87 / 0.75 | 90 / 6 |

The driving and AC phases belong to the mixed runs. Across six isolated mixed pairs Hub used **81% less RAM** and **4.70× the CPU** by median paired ratios. Its individual CPU ratios ranged from 4.13× to 5.08×. Six pairs with other lab jobs running put median CPU at 4.53×. The gap remained on a continuous 25-minute drive (4.10% against 1.48% of one core). Offering 4 Hz even while parked gave 4.37% against 1.09% overall in four more pairs. During the last 100 seconds of a long idle park, CPU still measured 3.64% against 0.24%.

Hub used less RAM and more CPU in all 59 complete pairs. Use the isolated rows for RAM. Identical Hub builds in the same sleep test measured 26.0 and 47.4 MiB of PSS when executable sharing differed. Anonymous plus shared memory stayed near 21.5 MiB. In the six isolated mixed pairs, median anonymous plus shared memory was 27.8 MiB against 277.0 MiB. Median total memory charged including cache was 34.9 MiB against 291.1 MiB. A file page [charged to another group](https://docs.kernel.org/admin-guide/cgroup-v2.html#memory-ownership) can still count towards PSS. Thirteen of 35,425 process samples were incomplete and excluded from PSS.

### Native recording on disk

An active recorder needs more space than a stopped SQLite file suggests. Hub held **32 MiB** in an open, unlinked file at the end of each mixed run. The [recording reserve](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/storage/db/recording_space.rs#L3-L20) gives it room to finish writes if another task fills the volume. Preserve it. The six isolated mixed runs ended at a median **38.32 MiB** for Hub including that reserve and **48.58 MiB** for TeslaMate including PostgreSQL. After shutdown the medians were **2.30 MiB and 65.23 MiB**. Checkpoint and WAL behaviour matter.

**The longer run reversed the live disk result.** During the 33 minutes that included a 25-minute drive and five-minute charge, 15-second samples reached **74.57 MiB for Hub and 65.82 MiB for TeslaMate**. At the end, before stopping, they used 70.09 and 65.82 MiB respectively. Hub’s 32 MiB reserve was still in place. This was one matched run.

After shutdown Hub occupied **19.75 MiB** on disk. Its SQLite database used 12.22 MiB of pages and had 6.84 MiB available for reuse. Packs added 0.62 MiB. The two largest tables, `sync_mutations` and `materialised_positions`, used 4.75 and 4.73 MiB. TeslaMate’s stopped cluster occupied **65.98 MiB**. Its database was 10.51 MiB and public relations including indexes used 1.62 MiB.

The smaller starting footprint can hide a larger cost per observation. Compare used SQLite pages and packs against public relations after multiple days, updates and compactions. This one short run includes initial schema cost. It cannot predict a year of growth or physical disk writes.

## History and space

A separate run generated 3,800 drives, 12,350,000 positions, 760 charges and 137,560 charge samples on the real TeslaMate schema. We seeded it directly, then used the restricted reader. The PostgreSQL database was **2.546 GB**. The whole cluster including WAL occupied **3.644 GB**. Sizes use decimal GB. This measures the cost of moving existing data into Hub.

The first full import retained **2.714 GB**, 1.066 times the source database. Its roughly one-second samples reached **22.496 GB** of Hub and temporary files excluding the source, 8.84 times the source. One spot check found 10.22 GB each in import staging and pack publication, with a further 1.27 GB in the spool. Budget for the peak, previous good copy, source and backups. Treat the sampled maximum as a lower bound.

The initial command took **55 min 51 s**, including 2,031.7 CPU seconds in Hub and 144.2 in PostgreSQL. Peak sampled PSS was 217.5 MiB for the importer and 367.2 MiB combined. The cgroup reached 3 GiB including file cache. Neither run triggered an OOM kill. Timing is specific to this low-priority, capped, shared host.

Forcing the full migration again without changing the source took **37 min 56 s**, reached **23.929 GB** (9.40× source) and left **3.038 GB** (1.19× source). Two 10.22 GB staging databases coexisted. This peak included the existing Hub data. With the 3.64 GB source cluster that is about **27.6 GB** before the OS, software and backups. Preflight may require more. Both stopped sizes met DEC-250’s approximate 1.5× target in this fixture. Both working peaks exceeded it.

The whole Hub directory includes `data/imports`. In the final two samples on each pass, its size fell from 12.934 to 2.714 GB and from 13.257 to 3.038 GB respectively. The last samples agreed with the independent directory totals after each command exited. After checking routes and stopping PostgreSQL, Hub occupied 3,037,609,984 bytes including a new 32 KiB SQLite shared memory file. The import directory occupied 8 KiB with no staging database left. An interrupted command might leave more behind.

**The unchanged pack check failed.** There were 2,947 distinct active packs before and 2,567 after. Reconstructing the sets matched both recorded checksums. All 2,440 physical packs and chunks remained. Hub added 126 files (323 MB) and kept 506 retired ones (328 MB). The catalogue recorded [24 hours of retention, with an extra hour allowed before file deletion](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/storage/db.rs#L173-L180). The new largest pack had 100,000 rows against 30,939. Check actual reclamation and what a paired reader downloads before treating this as a leak or a transfer regression.

**The selected data checks passed.** Session and charge sample counts agreed. The main positions table was empty for this packed history. For all 12.35 million positions, ordered hashes matched PostgreSQL across the three current layouts and the retired base. The 12 fields covered record, vehicle and drive IDs, UTC milliseconds, coordinates to six decimals, elevation, speed, power, binary odometer and both battery levels. This leaves other fields, device delivery and multi-car assignment open.

### The refresh boundary

With no paired client, Hub watched the synthetic PostgreSQL database while we committed five drives with 3,250 points each. The fifth also added a charge. We checked the materialised sessions and charge sample count plus the updated success marker every 250 ms. After a normal stop, five further drives and one charge were waiting at restart.

| Starting positions | Median to counts | Median to current | Range to current | Restart to current |
| ---: | ---: | ---: | ---: | ---: |
| 130,000 | 32.31 s | 32.56 s | 27.30–37.81 s | 31.33 s |
| 325,000 | 9.77 s | 9.77 s | 4.51–14.78 s | 2.53 s |
| 12,350,000 | 10.01 s | 28.37 s | 23.49–33.51 s | 81.83 s |

At the largest scale the five appends cost a median **23.60 CPU seconds each** across Hub and PostgreSQL. The sync pack set stayed stable. Catch-up after restart showed the new counts at 62.92 s. Even the initial start with no pending append took 80.67 s to refresh the success marker, including 78.69 PostgreSQL CPU seconds. Profile that database work and the delay between visible rows and confirmation separately.

We also grew one database across the [250,000-row limit](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/import/source_db/importer.rs#L612). The append ending at 249,806 counted rows took 53.36 s and changed the pack set. At 253,057 rows the next append took 9.78 s, created the [incremental view](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/import/source_db/importer/refresh_unchanged.rs#L110-L128) and retained that pack set. Offsets in the polling cycle also affect latency. Compare equivalent outputs before changing the threshold. No paired device was waiting for delivery.

## Where to start

This was the starting investigation on build 2475. Continue from the [completed comparisons](linux-recorder-20261220.md#large-history-and-recovery).

**Start with RAM and temporary space.** During the forced repeat, the Hub cgroup alone reached **2,583 MiB of shared memory**. Across Hub and PostgreSQL the highest observed anonymous plus shared memory was **2,768 MiB**. At that moment their processes accounted for about **189 MiB of PSS**. A process-only measure can miss temporary files in RAM. Linux [includes shmem within file](https://docs.kernel.org/admin-guide/cgroup-v2.html#memory-interface-files). Avoid adding it twice.

That peak left only **304 MiB** of the 3 GiB limit for everything else. It was a tight run. The [Linux maximum counter](https://docs.kernel.org/admin-guide/cgroup-v2.html#memory-interface-files) rose from 3,404 after checking the source to 445,136 after the first import and 915,509 after the repeat. That is 441,732 and 470,373 approaches to the limit between readings. These counters are cumulative and do not measure time lost to reclamation. Record memory pressure stall times on the next run.

The lab mounted `/var/tmp` in RAM. [SQLite checks that location](https://www.sqlite.org/tempfiles.html#temporary_file_storage_locations) before `/tmp` in the absence of overrides. Verify the backing store on the installation. Compare like-for-like with an explicitly disk-backed directory and charge the extra disk bytes to the same task.

The catalogue dates the old pack retirement **339.3 seconds** into the repeat. Hub shared memory peaked at 367.1 seconds. During a [base change](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/storage/db/v2_lineage_rebase.rs#L890-L897), Hub [copies five tables into temporary storage](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/storage/db/v2_lineage_rebase.rs#L756-L848) so the replacement keeps the same import state.

We isolated those five copies with system SQLite 3.45.1 on the stopped database, mounted read-only. Copying 12,492,121 state rows and one head held **1.074 GB** in an open, deleted SQLite file. With `SQLITE_TMPDIR` set before launch, that allocation followed the chosen device. On tmpfs it was charged as shared memory. On ext4 shared memory was zero but about the same amount was charged to file cache, and the file still consumed disk. This demonstrates a mechanism. The isolated SQL excludes the rest of the transaction and cannot account for the whole spike.

Two copies of the already reorganised database ran the first 570 seconds of a **third** import, with and without a disk-backed SQLite override. Neither showed the earlier shared memory spike. Both still reached 23.93 GB of working space. These were timed diagnostics. To reproduce the pressure, start again from the first import and trace the retirement transaction on the second.

A smaller control used **325,000 positions**, 100 drives and 20 charges. The same build completed both passes with a **512 MiB combined cap** on PostgreSQL and the importer, swap disabled. The first pass took 48.47 s and the repeat 27.64 s, against 40.73 s and 23.63 s with 3 GiB. Peak combined PSS on the first pass was 320.5 MiB and 320.7 MiB respectively. Both completed without an out-of-memory kill. The 512 MiB case reached its cap. The maximum counter rose by 3,760 and then a further 3,195 against zero for both 3 GiB passes. Route checks matched across the caps. One sequence per cap on this smaller source cannot size a VPS or establish capacity for the 12.35 million positions.

For initial publication, [the import capture](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/import/source_db/importer/import_publication.rs#L338-L374) makes a [private compacted database](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/import/source_db/stage/kept_archive.rs#L230-L302) with `VACUUM INTO`, then verifies the rows before compression. Free-space admission includes a compression bound and reserve. For the repeat, [the reader opens the prior stage while creating another](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/import/source_db/direct.rs#L404-L439). Preserve integrity checks, expiry, handback and crash recovery. Test these two causes of overlap separately.

## What gets recorded

**Waking straight into motion.** The car stayed asleep until an eight-second drive began, roughly 2.5, 7.5, 12.5, 17.5, 22.5 or 27.5 seconds after an established state check. Drive starts were rounded up to the next 250 ms tick. The experiment deliberately leaves no advance notice of movement.

| Six starts · 192 scheduled points | Trips closed | Stream points sent | Stored at those times | Linked to a drive |
| --- | ---: | ---: | ---: | ---: |
| Hub | 6 | 161 | 161 | 161 |
| TeslaMate | 1 | 24 | 22 | 21 |
| Hub with a 30 s sleep check | 1 | 22 | 22 | 21 |

The default Hub’s first stored motion was a median 0.94 s late. Its two-second account checks buy useful coverage at a real polling cost. The slower variant kept two moving readings at the 22.5 s offset without forming a trip. Both products filter very short measured distances. Check raw rows, links and summaries. These six offsets cannot estimate an everyday miss rate.

### Awake and driving

Both saved and linked every 4 Hz point in the twelve mixed drives (4,320 each) and one 25-minute drive (6,000 each). No differences in speed, power, charge level, odometer or coordinates beyond destination precision at those times. Full snapshots were less frequent on Hub, two against six per 90-second drive and 25 against 100 over 25 minutes.

When the outside temperature changed every 15 seconds on three two-minute drives, Hub recorded two of eight steps, TeslaMate eight. Hub saw one of the two front-left tyre pressure levels at stored precision, TeslaMate both. Hub kept the two range values at all 360 stream times. [TeslaMate’s stream mapping](https://github.com/teslamate-org/teslamate/blob/v4.5.0/elixir/lib/teslamate/vehicles/vehicle.ex#L1968-L1980) omits them. Both stored elevation. A [15-second Hub driving setting](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/docs/guides/configuration.md#L530-L548) recovered all eight temperature changes and both pressure levels. Total reads per 210-second run rose from 11 to 17. TeslaMate used 12.

On one long awake park before a drive, Hub took 78 full readings in minutes 0.5–13.5, TeslaMate five. Neither took a full reading in the last 100 parked seconds. Each saved all 360 subsequent stream points. Neither requested full data during the separate sleep tests. Hub checked the account list about every two seconds. TeslaMate checked the car about every 30 seconds.

### Charge totals and curve detail

Over two minutes of three-phase AC (11 kW reported, 230 V at 16 A), the targets were 0.3667 kWh added and 0.368 kWh drawn. Across twelve mixed runs Hub recorded a median **0.37 and 0.375 kWh** from 12 active readings, TeslaMate **0.32 and 0.26 kWh** from six. Both recorded 0.92 kWh added on one five-minute charge.

In four rapid charges after a drive, the median reported addition was 2.50 kWh on Hub and 1.76 on TeslaMate. We varied the start time for two further DC tests. One held 100 kW for 90 seconds. The other dropped from 100 to 60 to 20 kW in 30-second steps. Six starts each. The last column uses a five-second charging interval.

| DC measurement | Hub | TeslaMate | Hub at 5 s |
| --- | ---: | ---: | ---: |
| Constant power, median added of 2.50 kWh | 2.50 | 2.09 | 2.50 |
| Median absolute grid error, kWh | 0.075 | 0.480 | 0.040 |
| Active readings across six sessions | 54 | 93 | 105 |
| Median API reads in 144 s | 14 | 17.5 | 22.5 |
| Falling power, median added of 1.50 kWh | 1.50 | 1.09 | 1.50 |
| Median absolute grid error, kWh | 0.075 | 0.480 | 0.030 |
| Active readings across six sessions | 54 | 75 | 105 |
| Median API reads in 144 s | 14 | 14 | 22.5 |

Hub kept the full added counter on all 12 default runs. TeslaMate sampled the curve more often. It [adjusts cadence with power](https://github.com/teslamate-org/teslamate/blob/v4.5.0/elixir/lib/teslamate/vehicles/vehicle.ex#L2433-L2434) and [subtracts the first reading](https://github.com/teslamate-org/teslamate/blob/v4.5.0/elixir/lib/teslamate/log.ex#L720-L725), so late detection matters. The five-second experiment cost more calls. It leaves the first detection interval unchanged. These tests used a zero start and immediate disconnection. Grid truth came from the input power integrated over time.

### Losing the stream

With full reads still available, three 15-second stream outages left 1,260 of 1,440 scheduled frames available. Hub saved 1,132 and TeslaMate 1,251. Each linked all frames sent. Median time from service return to a new frame was **10.75 s for Hub and 0.75 s for TeslaMate**. Hub took two fallback readings during each outage, TeslaMate one. The median longest silence across all linked moving readings was 10.08 s against 11.66 s. Both measures matter.

In separate three-minute drives both returned 1.75 s after a five-second outage. After 30 seconds out Hub took 15.50 s against 1.50 s. After 60 seconds out it took 19.25 s against 0.75 s. Hub’s fallback kept the longest gap in moving data near ten seconds during both longer breaks. TeslaMate’s was about 15 seconds. Preserve fallback and test a faster reconnect within provider limits.

### Losing the recorder

We killed only the application, 57 or 72 seconds into a two-minute drive or AC charge, and relaunched it five seconds later. The source kept moving. PostgreSQL stayed up. There were two trials per product per event and four extra Hub trials to inspect open rows.

- Hub closed one session each time. TeslaMate left the original open and closed a second session in all four cases by the observation cutoff, 50 seconds after the event. The first new linked reading arrived 5.32–5.42 s after the kill on Hub and 8.75–9.01 s on TeslaMate.
- The four observable open-session trials per product retained all **532 active timestamps each** seen during downtime, with the same selected values, row IDs and session links. The initial Hub observer saw only materialised rows. Its intermediate results remain blank.
- Every interrupted drive had an unlinked stream timestamp at the kill boundary, with the server write logged within 1 ms. TeslaMate also missed a stream timestamp on resumption and had one duplicate motion timestamp per drive. No observer can turn a server write into a confirmed commit. Check durable rows, new observations and session summaries separately. This leaves power loss, database failure and reboot untested.

## CPU follow-up

In an independent symbolised repeat, the configured-car lookup appeared in **62.15%** of CPU samples over the middle 345 seconds. SQLite parsing appeared in 67.38% and reading the schema in 61.70%. These call stacks overlap. During sleep the lookup fell to 16.36%, with store opening at 21.01% and reading the export queue at 14.14%. Re-profile both workloads. Removing the entire lookup alone would leave a material CPU gap if the other costs stayed constant.

The [supervisor](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/collection/collector/owner_supervision.rs#L384) repeatedly asks for [configured vehicles](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/storage/db/live_sync.rs#L20), opening a [new reader](https://github.com/magrathean-uk/tesatlas-hub/blob/8c078e8ab4eba3f3508b5e2cae192591235d90ef/src/storage/db/store_opening.rs#L669). The exact SQL on a copy of the stopped test database cost median 1,797 μs of CPU per call fresh, 30.6 μs reusing the connection and 5.0 μs reusing its prepared statement. Nine rotating rounds of 400 reads per variant returned the same eleven values. A prepared statement saw five successive commits with successful WAL checkpoints. This isolates query cost. Full service safety, savings and lifecycle behaviour remain untested.

Test one supervised, bounded reader that executes the query afresh. Preserve admission, stop, revocation, database identity, replacement, settings and retirement. Release cursors between iterations. Require tests for writer progress and no old transaction or read after cancellation. Keep the current poll rates and compare the packaged candidate with both baselines.

## Evidence boundary

Exa searches and an upstream check found several different definitions of memory. The [Docker guide](https://docs.teslamate.org/docs/installation/docker/) specifies 1 GB for installation and recommends 2 GB for the machine. [SelfHost Atlas](https://selfhostatlas.com/self-host/teslamate) reports 534 MB idle for its setup. An older [user snapshot](https://github.com/teslamate-org/teslamate/discussions/1841) reports 164.9 MiB for the application and 227.6 MiB for PostgreSQL. Only the paired runs above use this workload and memory accounting. The [upstream roadmap](https://github.com/teslamate-org/teslamate/discussions/5558) describes modular sources and a possible move to Rust. Recheck the released version when running a new comparison.

Two reports found through Exa suggest further tests. [The earlier offline recovery issue](https://github.com/teslamate-org/teslamate/issues/5534) was closed. It involved the car being marked offline after repeated API timeouts. Our gap tests kept REST online. [Partial Fleet payloads](https://github.com/teslamate-org/teslamate/issues/5583) raise a separate problem when fields arrive at different times. Neither report counts as a defect observed here.

The [TeslaMate FAQ](https://docs.teslamate.org/docs/faq/) explains the lack of historical trip backfill from the vehicle API. Verify the [MQTT contract](https://docs.teslamate.org/docs/integrations/mqtt/), SQL consumers, dashboard, API, prices, geocoding and exports separately. No measurement here establishes real battery drain, live rate limits, uninterrupted service, a minimum VPS size or installed recovery.

Earlier [drive replay](https://github.com/magrathean-uk/tesatlas-hub/issues/326#issuecomment-7793839072), [charge replay](https://github.com/magrathean-uk/tesatlas-hub/issues/328#issuecomment-7792210061), [195-second stall](https://github.com/magrathean-uk/tesatlas-hub/issues/332#issuecomment-7798247941) and [publication timing](https://github.com/magrathean-uk/tesatlas-hub/issues/315#issuecomment-7795719021) used other builds or input contracts. Preserve the incomplete endurance record (private 17 December handover). The 9 December reader comparison (private decision log) recorded a 137.7-second direct sync of all history. Reported transfers were 1,787 MB direct and about 164 MB through Hub. Its section 4 target file remains unavailable. No current reader win follows.

The private evaluation record `runs/eval-20261220` contains the exact input pins, scripts, counters, synthetic events and outputs, paired CSVs, profiles and checksums. See `results/output/summary.md` for the expanded tables and `README.md` for reproduction. Use the [current work order](master-plan.md) to decide what passes.
