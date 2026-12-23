# Linux recorder development · 20–21 December 2026

**TeslaMate remains the only live recorder.** The [2509 branch](https://github.com/magrathean-uk/tesatlas-hub/commit/6500f914137c44a8a1118f8ad9e8f21447f64710) changes reduce memory and disk pressure during migration, keep more changing readings and improve the cost of continuous recording. The evidence below comes from synthetic sources in isolated namespaces. See the [original comparison](recorder-benchmark-20261220.md), [remaining work](master-plan.md) and [checkout guide](STATE.md).

## How to read the results

Compare each change with the frozen amd64 Hub at `8c078e8ab4eba3f3508b5e2cae192591235d90ef` (2475). The competing recorder is TeslaMate 4.5.0 with its PostgreSQL database. Source-history tests use a freshly migrated PostgreSQL 18 database. None of the scenarios connects to a real vehicle. A local branch or a successful package test gives no authority to move a vehicle, publish a build or retire a dependency.

- Recorder tests count the application and its database together. A native Hub recorder uses SQLite. The separate history importer reads PostgreSQL as well. PSS apportions shared memory between processes. Anonymous plus shared memory, charged file cache, total charge and allocation pressure answer different questions.
- History space includes Hub, staged data, the spool, named temporary files and open deleted files. A sampled peak can miss a brief overlap. Retained size, the high-water mark during work and the free space required to start a step are separate. The PostgreSQL cluster, OS, binaries and backups need additional capacity.
- The lab limits the measured group to 1.5 CPU cores, two assigned logical processors and no swap. Memory is 3 GiB unless stated. Concurrent runs on separate CPUs share a disk. Only use these runs for functional results and resource bounds. For recorder performance require six serial rotations on the same pair of CPUs per workload.
- Each release package has an input revision, build number and hashes. Build numbers 2482 and 2503 each identify two different development lines. Match the revision. Earlier commits in the following sections isolate individual changes. Keep the earlier measurements with their actual code.

## Normal recorder performance

The final test ran six rotations per workload with one recorder at a time on the same CPU pair. Each row gives the median across six runs. For memory, each run contributed its own median and p95. Disk includes the live emergency reserve and any held files. TeslaMate includes its database. CPU is measured as a percentage of one logical core.

| Workload and measure | Hub 2475 | Hub 2509 | TeslaMate 4.5 |
| --- | ---: | ---: | ---: |
| Mixed PSS median / p95, MiB | 54.67 / 64.03 | 56.59 / 62.48 | 285.28 / 289.39 |
| Mixed disk at end, MiB | 38.32 | 37.66 | 48.59 |
| Mixed disk after stop, MiB | 2.30 | 1.64 | 65.23 |
| Mixed CPU mean / p95, % | 4.04 / 5.67 | 1.89 / 3.39 | 0.93 / 2.54 |
| Mixed vehicle reads | 31 | 35 | 18 |
| Sleep PSS median / p95, MiB | 47.33 / 47.36 | 47.84 / 47.87 | 275.54 / 275.56 |
| Sleep disk at end, MiB | 33.58 | 33.58 | 43.13 |
| Sleep disk after stop, MiB | 1.08 | 1.08 | 48.76 |
| Sleep CPU mean / p95, % | 0.97 / 1.96 | 0.85 / 1.69 | 0.42 / 0.65 |
| Sleep vehicle reads | 89.5 | 89 | 6 |

Hub 2509 beat TeslaMate on median PSS, p95 PSS and live disk at the end of all six pairs in each short workload. Relative to 2475 the mixed median rose 1.92 MiB while p95 fell 1.55 MiB. Hub used roughly twice TeslaMate’s CPU and made substantially more sleep requests. See [six hours of repeated drives](#six-hours-of-repeated-drives-and-charges) before judging disk usage.

The mixed test scheduled 360 moving points per run. All three recorded them. The median number of saved detailed snapshots rose from two on 2475 to six on 2509, matching TeslaMate. Both Hubs captured twelve active charge readings against six on TeslaMate. Median absolute errors on added and input energy were 0.003 and 0.002 kWh on 2509 against 0.047 and 0.108 kWh on TeslaMate. All 24 final delivery cases across short drives, parked use, the overnight run, the cycle traces and encrypted stream failures had complete logical and physical layouts at the checked points. Those checks covered 138,761 catalogue rows.

## Small history and memory pressure

The first import created a physical history. The second forced another full pass against the identical source. The 325,000-position case has 100 drives, 20 charges and 3,620 charge samples. It stays below the compatibility pack limit. Peak Hub PSS and total space were lower in each of the following pairs.

| Candidate and pass | Peak Hub PSS in MiB, reference → change | Peak Hub and temporary space in MB, reference → change |
| --- | ---: | ---: |
| Smaller encoder, first | 212.7 → 69.4 | 592.39 → 374.05 |
| Smaller encoder, repeat | 64.3 → 49.3 | 622.86 → 382.26 |
| Combined through the fold change, first | 212.4 → 70.5 | 592.39 → 351.49 |
| Combined through the fold change, repeat | 144.2 → 49.5 | 622.85 → 382.25 |

The smaller encoder run is `6c628ac72d3980ed99c72261ccb8ea622209d025`. The combined run is `2b949720dc28566d92fe4c8625f980af54346d40` (2490). Each row is a single pair at 3 GiB. The baselines vary with sample timing. The memory pressure trials below use four pairs per medium at 512 MiB on the smaller encoder branch. Values are medians of the individual peaks. Count pressure stalls over each run.

| SQLite temporary files and pass | Hub PSS in MiB | Whole group anonymous + shared in MiB | Hub and temporary space in MB | Memory limit events | Time stalled in seconds |
| --- | ---: | ---: | ---: | ---: | ---: |
| RAM, first | 213.2 → 70.5 | 295.1 → 152.6 | 591.87 → 369.82 | 3,861.5 → 1,025 | 0.600 → 0.179 |
| RAM, repeat | 107.8 → 49.0 | 195.2 → 136.1 | 622.86 → 382.26 | 3,189 → 12 | 2.611 → 0.021 |
| Disk, first | 214.0 → 70.5 | 295.8 → 152.6 | 591.87 → 387.43 | 4,012.5 → 1,071 | 0.622 → 0.238 |
| Disk, repeat | 68.4 → 49.1 | 156.0 → 135.9 | 622.86 → 382.25 | 3,186.5 → 18 | 1.221 → 0.654 |

There were no out-of-memory events or kills. The group can still hit its limit with cache included. Peak Hub PSS and measured disk fell in every pair. Stall time increased on one disk repeat. The temporary filesystem choice matters more once an import actually retires a large previous lineage.

### Combined changes at 512 MiB

Four fresh pairs per medium compared 2475 with `d2f8a187b9683f6d0d5f0060290741a2f71eb824` (2508), alternating recorder order. Each pair included a first import and an unchanged repeat. The 16 paired observations all showed lower Hub PSS, lower group anonymous plus shared memory, fewer memory limit events and lower working space. Each result passed the history checks. The following are medians.

| Temporary files and pass | Peak Hub PSS, MiB | Peak group PSS, MiB | Peak anonymous + shared, MiB | Working MB | Limit events | Stall seconds |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| RAM, first | 208.4 → 55.9 | 310.4 → 157.9 | 295.7 → 151.6 | 592.39 → 403.04 | 3,785.5 → 1,036.5 | 0.534 → 0.197 |
| RAM, repeat | 103.6 → 34.3 | 210.5 → 142.3 | 197.0 → 135.1 | 622.86 → 382.25 | 3,185.5 → 14 | 2.883 → 0.048 |
| Disk, first | 213.9 → 58.0 | 315.9 → 160.3 | 295.9 → 152.7 | 592.39 → 361.35 | 3,454 → 1,081 | 0.601 → 0.260 |
| Disk, repeat | 76.5 → 35.4 | 183.0 → 143.3 | 166.5 → 135.2 | 622.86 → 382.25 | 3,238.5 → 13.5 | 4.917 → 0.080 |

Disk-backed initial space on 2508 ranged from 341.19 to 406.65 MB. One first pass stalled for 2.022 seconds and was worse than its control. With file cache charged, both builds could reach 512 MiB. Neither had an out-of-memory event. The stopped directory fell from 72.75 to 71.24 MB. The largest repeat saving came during work. A 512 MiB import test does not size a whole VPS.

### What changed in the importer

1. Move both history heads and their bridge in one immediate SQLite transaction. Foreign keys are checked at commit. The previous implementation duplicated rows into temporary tables.
2. Use a fresh sealed insert-only stage as the archive image after independent checks. Keep the compact-copy path for edited restores. Reuse a decoded predecessor only after the checkpoint, car, position and limit checks pass. Gated recovery recognises interrupted private stages by their specific names.
3. Encode with a 1 MiB history window. Existing wide-window archives still decode. Count rows by table using the table key during digest verification. A separate accounting experiment roughly halved SQLite reads for that operation.
4. For a full online history snapshot near the pack ceiling, check the complete fingerprint and seam before folding the previous lineage. This preserves the old packs on an unchanged pass. A changed source near the ceiling can require a second capture. The earlier eager fold and capacity retry still apply where needed. Normal bounded refresh and handback have their own paths.

The import checks compare three position layouts with PostgreSQL across 12 fields, compare drive, charge and sample values, verify archive bytes, restore and check the logical digest, and check SQLite integrity and foreign keys. Separate low-space, killed process and changed-source cases verify recovery. A matching position hash does not verify every temperature, address, price or client-visible value.

## Large history and recovery

These complete runs used 3,800 drives, 12,350,000 positions, 760 charges and 137,560 charge samples. The source database was about 2.546 GB. Both builds read separate copies of the same logical fixture. The first comparison isolates the initial transaction and archive changes at `c5f76567df4cbefb63cad5d62a82f8111d46b2f5` (2478). The temporary filesystem used RAM. All numbers are sampled peaks except the final column. GB is decimal.

| Build and pass | Hub PSS, MiB | Group PSS, MiB | Group anonymous + shared, MiB | Hub shared, MiB | Working GB | Retained GB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2475 first | 232.5 | 383.5 | 361.5 | 2.0 | 22.496 | 2.714 |
| 2478 first | 225.9 | 376.6 | 361.9 | 1.8 | 15.521 | 2.716 |
| 2475 repeat | 181.5 | 334.6 | 2,739.8 | 2,555.6 | 23.929 | 3.038 |
| 2478 repeat | 180.3 | 333.6 | 314.7 | 119.2 | 14.863 | 3.040 |

The repeat used 38% less working space. The largest change in memory was shared space for deleted files kept open during the replacement. PSS alone missed it. The original repeat peaked at 2,557 MiB of open deleted files on the RAM filesystem against 119 MiB on 2478. The monitor could not classify these reliably as SQLite by name. Counting only named SQLite files would have missed the peak. Both groups reached the 3 GiB limit with file cache included. Neither had an out-of-memory event. The first-pass anonymous plus shared peak was 0.4 MiB higher on 2478 and the retained data cost about 2 MB more. Treat the first comparison as a working-space improvement. Do not use it to size a smaller machine.

Both runs reproduced the PostgreSQL route hash in all three layouts. Independent checks restored each 10,219,765,760-byte archive image, verified its digest, and compared the session and sample data. Both repeats still replaced 506 objects with 126 despite identical logical data. On stopped copies, changing only the retirement date demonstrated that nothing expired in the grace period. After it, precisely the 506 retired objects were reclaimed, about 328.46 MB on each build. Active objects were unchanged. A further pass removed nothing. The copies then occupied 2.708 GB on 2475 and 2.710 GB on 2478.

### Avoiding an unnecessary replacement

Full import on 2490 then repeated the same 12.35 million positions. All three route layouts and the restored 10,219,765,760-byte archive passed the checks. At 506 live packs, the previous 504-pack trigger would replace the lineage again before checking whether the data changed. After the change, zero packs retired. The original objects stayed active and there was nothing for the expiry checks to remove. A stopped copy took 2.655 GB, about 1.04 times the source. The repeat working peak was still 5.69 times the source.

| Pass | Hub PSS, MiB | Group PSS, MiB | Anonymous + shared, MiB | Hub shared, MiB | Working GB | Retained GB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2490 first | 147.6 | 304.1 | 275.4 | 1.7 | 15.410 | 2.655 |
| 2490 repeat | 74.1 | 286.1 | 220.7 | 2.1 | 14.478 | 2.655 |

Under the same 3 GiB cap the group still reached the limit with cache included. There were no out-of-memory events. First-pass limit events fell from 381,127 to 309,832. On repeat they fell from 260,167 to 198,599. The group's time stalled on memory fell from 160.8 to 82.3 seconds on the first pass but rose from 182.5 to 211.5 seconds on repeat. These concurrent tests do not prove a speed improvement.

### Full 2509 package

A second comparison covered both temporary filesystems. Each row includes PostgreSQL and Hub in the measured group. The PSS columns separate Hub from the whole group. Working and retained sizes count the Hub side only, including held files and the reserve. The reference is 2475, and each arrow points to 2509.

| Temporary storage and pass | Hub PSS MiB | Group PSS MiB | Anonymous + shared MiB | Working GB | Retained GB |
| --- | ---: | ---: | ---: | ---: | ---: |
| RAM first | 232.5 → 127.5 | 383.5 → 292.0 | 361.5 → 270.1 | 22.496 → 15.429 | 2.714 → 2.655 |
| RAM repeat | 181.5 → 66.5 | 334.6 → 279.7 | 2,739.8 → 226.5 | 23.929 → 14.478 | 3.038 → 2.655 |
| Disk first | 234.1 → 127.8 | 383.4 → 288.8 | 363.1 → 271.4 | 22.495 → 15.460 | 2.714 → 2.655 |
| Disk repeat | 172.0 → 63.3 | 325.6 → 276.4 | 314.7 → 220.6 | 23.929 → 14.478 | 3.038 → 2.655 |

On repeat the reference held 2,557 MiB of deleted files on RAM-backed storage or 2,548 MiB on disk. Both fell below 2 MiB in the corresponding location. Simply moving temporary files to disk still left the reference at 23.93 GB. The largest repeat still needed roughly 11.82 GB above the candidate’s retained footprint. The 512 MiB free-space floor alone cannot predict completion.

Cache-inclusive memory still reached the 3 GiB limit. There were no OOM events. With RAM-backed temporary files the first and repeat limit counts changed from 381,127 and 260,167 to 356,929 and 186,459. With disk they rose from 365,802 and 129,820 to 386,558 and 184,104. Memory stalls fell from 160.8 and 182.5 seconds to 58.1 and 40.9 on RAM, and from 97.0 and 51.6 to 55.4 and 46.8 on disk. These were single runs per combination. Shared storage and concurrent experiments affect timing.

In both 2509 cases all three layouts, restored archives and session counts passed. Zero packs retired on identical input. Both expiry passes left the published files alone. Further checks against PostgreSQL covered both ranges, cabin and outside temperature, climate status, 13 unpopulated fields and all 760 charge prices. These ran on the disk reference and both 2509 histories. Every repeated parent across split packs had to agree before counting it once. The 12-field route comparison covered all 12,350,000 positions.

### A correction to an early drive and price

A forced migration changed point 2 from 14 to 27 kW and charge 1 from 2.15 to 4.25 with no extra rows. Both packages published the two corrections. On the 325,000-point control, the second peak fell from 663 to 609 MB and Hub PSS fell from 207.5 to 79.7 MiB. The large case is the important sizing result.

| 12.35 million positions, disk temporary files | 2475 | 2509 |
| --- | ---: | ---: |
| Corrected import working peak | 25.532 GB | 23.748 GB |
| Hub PSS peak | 242.9 MiB | 139.9 MiB |
| Group anonymous + shared peak | 381.1 MiB | 282.7 MiB |
| Limit events / memory stalls | 329,429 / 91.6 s | 479,266 / 95.4 s |
| Stopped before cleanup | 3.357 GB | 3.627 GB |
| After reclaiming unreferenced files | 3.357 GB | 3.298 GB |
| After retirement grace | 3.027 GB | 2.968 GB |

The corrected repeat saved only 7% of peak space. **2509 initially retained 270 MB more.** Its first census reclaimed 506 unreferenced objects totalling 328,460,926 bytes. These were separate from the 506 retired packs in both builds. Neither the fresh nor grace-period checks deleted any retired files. Beyond grace the copies reclaimed exactly the retired objects. A further pass reclaimed nothing. The earlier route reconstructed from retired packs matched the unedited control. Catalogue, active files and kept archive were verified separately. This is a reason to investigate redundant publication and cleanup timing before choosing a disk size.

The original checker assumed the current packs could simply be concatenated. On a changed history the compatibility format carried a base and an amendment. The revised check read both records, required all other values to agree, applied the changed power and cost in memory, and used the active physical snapshot to select stable chunks. It verified the 12-field route against SQL in each layout. A 14.48 GB unchanged repeat cannot predict the space needed for a correction.

## Native capture

The cadence adjustments apply to direct Owner continuous recording when the relevant interval was omitted. Moving details default to 15 seconds during a healthy stream. A fresh active fast-charge reply with positive power requests the next read after five seconds. Explicit intervals, other providers, the ten-second moving fallback, account waits, refusal and sleep policy keep their previous behaviour. A faster schedule can increase request costs and still miss the beginning of a charge.

| Exercise | New Hub | Reference Hub | TeslaMate |
| --- | ---: | ---: | ---: |
| Moving points, three 120-second 1 Hz routes | 360 | 360 | 360 |
| Changing temperature steps observed, out of 24 | 24 | 6 | 24 |
| Estimated and ideal range fields, each out of 360 | 360 | 360 | 0 |
| Vehicle reads per 210-second detail trial | 17 | 11 | 12 |
| Valid active readings on six constant fast charges | 105 | 54 | 93 |
| Valid active readings on six tapering fast charges | 105 | 54 | 75 |
| Median absolute input energy error, constant, kWh | 0.025 | 0.08 | 0.48 |
| Median absolute input energy error, taper, kWh | 0.02 | 0.08 | 0.48 |
| Vehicle reads across all 12 rapid charges | 270 | 168 | 187 |
| Eight-second trips closed across six wake offsets | 6 | 6 | 1 |
| Linked motion points on those wakes, out of 192 scheduled | 157 | 158 | 20 |

The detail trials ran at `9a0767aa16f67ace3c7bcdcfee10474c5197be42`. Explicitly setting 60 seconds preserved the older cadence. The rapid trials ran at `a089caf2bc0adfabd98b1a9263d0e99c4b97f883`. They used 90 seconds at 100 kW or equal steps at 100, 60 and 20 kW with six different starts. Median absolute energy-added error was zero on each Hub version and 0.41 kWh on TeslaMate for both patterns. A linked range field is not a guarantee that an independent fresh measurement occurred.

The wake and restart trials ran at `f8ef300e77c0f7bd1fcfe103948bcd468ce30f29` (2489). The two Hub versions linked every delivered moving stream point in the short wakes. Their streams opened after movement began. The one-point difference is consistent with timing variation. Sleep requests are part of the operating cost.

### Restart

We killed the application at two offsets in a drive and two in an AC charge, then restarted it after five seconds. The source continued. PostgreSQL stayed running. Both recorders kept every reading visible in the open sessions while the application was down, 538 on Hub and 532 on TeslaMate. The row IDs, selected values and session links survived. Hub resumed in a median 5.35 seconds and closed a single session in all four cases. TeslaMate resumed in 9.76 seconds, split all four sessions and left one open in each at the cutoff. Each TeslaMate drive had one duplicate motion timestamp. Check the boundary between a network write and a committed point separately. Power loss and reboot remain open.

The packaged 2509 repeat added exits one second before and five seconds after the scheduled end. Each product had four driving and four charging trials. The application was killed inside a private namespace. After a five-second pause it restarted against the same data while the car model kept advancing. We opened the store while the application was down to distinguish a committed row from an event still in flight.

| Outcome | Hub 2509 | TeslaMate |
| --- | ---: | ---: |
| Readings visible while down that survived with the same ID, session and selected values | 1,534 / 1,534 | 1,516 / 1,516 |
| Trials ending in exactly one closed session by the cutoff | 8 / 8 | 1 / 8 |
| Median time from kill to next active reading in the four mid-session tests | 5.37 s | 9.01 s |
| Moving stream times linked / sent out of 1,920 scheduled | 1,866 / 1,869 | 1,842 / 1,847 |
| Active full readings linked / offered | 82 / 82 | 58 / 62 |
| Duplicate active times | 0 | 2 |

All three unlinked Hub frames were logged by the source within 1 ms of the kill. The other 51 scheduled motion times were never sent. Each Hub trial ended with both pack layouts matching the materialised data. TeslaMate split the four mid-session cases. In three more cases its sole session remained open at the 210-second cutoff. We did not establish how later activity would affect it. This exercise measures application death with storage and the rest of the machine still healthy.

### Missing, repeated and delayed readings

Build 2489 kept 360 motion times when 72 frames were resent. TeslaMate kept the same times plus 72 duplicates. Both kept 360 readings when a subset of values was absent from 36 frames. Separate tests with two simultaneous vehicles kept 2,160 moving times per recorder over three trials. Full value equality outside the measured fields remains open.

A different trial withheld 36 moving frames, then delivered each 500 ms late. Both earlier Hub builds saved 324 points against 360 on TeslaMate. Build `c75e820d80d991e7db80fb8b6a2c1303e363e594` (2493) saved all 360, also when 72 points arrived late in pairs and were then replayed. The private write path can fill a missing measurement in the bounded recent tail of an open drive. It cannot rewind the current reading, cross a stop, change the endpoint or revive a retired car.

Build `0968d089bf3532423e5ea0aaac708dcadbf3f0e8` (2502) preserved movement across a confirming poll. That saved all points in the 1.25-second and wave cases. It still missed six of 360 in each of the 8- and 8.25-second cases. On 2508 the tail holds at most 64 recent positions and 15 seconds, subject to a continuing chain of movement. Separate safeguards still limit evidence across sources. A late reading cannot change the current vehicle state.

The 2508 package saved 4,677 of 4,680 distinct scheduled motion times over 13 trials including replays, bursts, pairs, partial frames and moving polls. All 13 drives and charges closed. We found zero duplicate motion times and zero wrong values on the fields compared. Three deliberate delays of exactly 15 seconds all survived. **Three of 15.25 seconds were all rejected.** Count these rejections for the operator and compare longer delays with TeslaMate before calling capture complete.

### Stream breaks

After a 5, 15, 30 or 60 second break, build 2489 resumed streaming in 2.25, 4.25, 24.50 and 13.50 seconds respectively. TeslaMate resumed in 1.75, 0.75, 1.50 and 0.75 seconds. The slower return to streaming is a real deficit. The fallback polls kept the longest silence across the longer breaks nearer 10 seconds against 15 seconds. All offered moving frames survived in these four trials. Faster reconnection still has to respect provider refusals, retry timing, sleep and rate limits.

### Encrypted stream interruptions on 2509

Twelve traces per product covered three returns from each outage. The table gives the median seconds from the end of a forced interruption to the next stream sample. Fallback polling can provide some data during a break.

| Break | 2475 | 2509 | TeslaMate |
| --- | ---: | ---: | ---: |
| 5 s | 1.50 | 1.00 | 1.75 |
| 15 s | 8.00 | 0.75 | 0.75 |
| 30 s | 21.00 | 0.50 | 1.50 |
| 60 s | 18.25 | 1.50 | 0.75 |

All three saved all the streamed times they received. Of 7,320 possible while the source was available, 2475 saved 6,745, 2509 saved 7,271 and TeslaMate saved 7,263. Total vehicle reads were 201, 268 and 192. The shorter recovery costs more requests. Keep backoff, refusal behaviour and the one-minute case under review.

### Two cars recording together

Three rotations per recorder used two overlapping synthetic cars with distinct routes and simultaneous AC and DC sessions. Each product saved 2,160 of 2,160 moving timestamps. No motion point was duplicated, assigned to the wrong car or left unassigned. All six drives and charges closed per product. The newer Hub and TeslaMate both took and saved 36 detailed driving readings. The old Hub took and saved twelve.

| Per charge | 2475 | 2509 | TeslaMate | Target |
| --- | ---: | ---: | ---: | ---: |
| AC active readings | 12 | 12 | 7 | — |
| AC added kWh | 0.37 | 0.37 | 0.33 | 0.367 |
| AC input kWh | 0.35–0.36 | 0.35 | 0.32 | 0.368 |
| DC active readings | 9 | 16 | 17 | — |
| DC added kWh | 2.50 | 2.50 | 2.32 | 2.50 |
| DC input kWh | 2.53 | 2.44–2.46 | 2.22 | 2.50 |

Hub 2509 came closer than TeslaMate on these energy examples. It still undershot DC input and captured one fewer active DC reading per session. The 24 per-car and per-layout checks across both Hub builds found no missing records at shutdown. The physical packs allocate local car numbers. The checks resolved those numbers through the car records and matched each external identity and its contents to the catalogue. These three rotations support functional conclusions.

## Working with little free space

Build `2707ba192228a519f493ff0e4d0333d1e10735e4` (2491) measures the compressed archive before refusing a direct capture on its worst-case estimate. It uses the same encoder and counts bytes without keeping a second output. It checks length and content again when writing. A tight volume can therefore pay for an extra compression pass.

Build `5c8dbb88ccfff21779f9b6c01a7774ea58b45d84` (2492) can admit a first direct history head one physical pack at a time. Every enabled route layout must finish. The per-pack working allowance and the free-space floor still apply. On refusal the gate protects cleanup of newly created objects. Existing heads, replacements and rebuilds keep their original admission checks.

| 2.5 GiB private filesystem, 1.3 million positions | Result |
| --- | --- |
| 2490 | Archive refused. Required 1,622,192,476 bytes with 1,439,596,544 free. |
| 2491 | Archive fitted. Preparing the first physical head required 3,225,477,120 bytes with 1,395,703,808 free. No import committed. |
| 2492 | Both passes kept all 400 drives, 80 charges, 14,480 charge readings and 366 distinct packs. Sampled footprints were 1.489 and 1.525 GB. |
| 2492 with an extra 280 MiB occupied until refusal | The preparation stopped without a partial file, committed drive or visible pack. Removing the load and retrying on the same volume passed the same checks. |

The target was a limited tmpfs. The PostgreSQL cluster and operating system were outside that volume. This is a capacity and error-path exercise. Use the disk-backed trials for RAM sizing. Compare the actual head, sequence, pack hashes, restored archive and route values on the repeat. A forced import reports `imported` even if it reuses the head. Sequence reservations survive a failed build. The clean run retained sequence 1. The retry and its repeat both used sequence 2.

### Interrupted first publication

On builds 2492 and 2495 we killed the importing process after it had installed its archive and was writing physical packs. No failed head or partial session became visible. Both retries on the original volume restored all 1,300,000 positions and reproduced the PostgreSQL digest in all three layouts. The subsequent repeat kept the same sequence and pack hashes.

Recovery and reclaim are separate. One explicit `storage-census --reclaim` on the stopped synthetic copy removed 107 unreferenced objects, about 34.9 MB. The next pass removed nothing. The digest trace on 2495 confirmed that every removed object belonged to the interrupted writer. All 366 active route objects survived. The other small file was a prepared map referenced by the catalogue. The tool also rechecked the restored archive, SQLite integrity, foreign keys and session values. A restart alone can leave unreachable packs on disk.

## Following a changing history

Build `d06864402c62b381fc15ffca8b9eed7cae10d1a1` (2494) and reference 2475 each started with a synthetic PostgreSQL history. We appended five drives while the service ran, stopped it, appended another five and restarted it. Finally we forced a full import and compared the three active route representations with the source. These measurements share Hostman with other trials. In particular, the elapsed times are diagnostic.

| Starting drives | Final positions | Refresh peak Hub PSS, MiB | Refresh peak space, MB | Median time to local view, s | Catch-up after restart, s | Forced import peak space, MB |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 40 | 162,500 | 234 → 112 | 365 → 311 | 34.06 → 41.33 | 31.17 → 55.78 | 339 → 325 |
| 75 | 276,250 | 229 → 88 | 516 → 469 | 9.51 → 9.76 | 2.15 → 2.18 | 596 → 461 |
| 100 | 357,500 | 103 → 90 | 87 → 84 | 9.84 → 9.70 | 4.27 → 3.65 | 757 → 583 |

Each arrow runs from 2475 to 2494. The smallest case used less memory and space but took longer to refresh. Repeat it without competing imports before making a latency claim. The 75-drive case crossed the 250,000-row threshold for automatic full publication. Below it, publishing a new route could take roughly 55 seconds. Above it, a local view could update in about ten seconds while the previous route stayed active. All three forced imports agreed on the position values. A local refresh time cannot establish when a paired reader sees the route.

## Charging continuity

Four 420-second AC scenarios on build `d06864402c62b381fc15ffca8b9eed7cae10d1a1` (2494) used a 90-second first segment and 100 seconds of further charging. Expected added energy was 0.581 kWh from the counter. The independent mains model of three phases at 230 V and 16 A gives 0.583 kWh. We checked the timestamps, counter, power, voltage including missing readings and parent for each active reply.

| Scenario | Sessions, Hub / TM | Added kWh, Hub / TM | Grid kWh, Hub / TM |
| --- | ---: | ---: | ---: |
| Pause with cable attached | 1 / 2 | 0.58 / 0.49 | 0.57 / 0.46 |
| Unplug and reconnect | 2 / 2 | 0.59 / 0.50 | 0.55 / 0.46 |
| Reported energy counter reset | 2 / 2 | 0.59 / 0.50 | 0.55 / 0.46 |
| Connected pause with missing voltage | 1 / 2 | 0.58 / 0.49 | 0.57 / 0.46 |

Both Hub builds kept all 19 active replies in each case against TeslaMate’s 11 of 11. Hub made 41 vehicle reads per case against 20. The longest active interval was about 10.1 seconds against 21.5 seconds. The Hub session boundary follows cable continuity and the counter. Keep this distinction visible in consumer comparisons. Neither recorder can know a missing voltage from the car. The mains comparison uses simulated truth.

## Emergency space while recording

These are deliberately full disposable 1,536 MiB Linux filesystems. Each held one freshly configured Hub. Neither the host nor a real recorder was filled. The source scheduled a 90-second drive at four points per second and a charge. First an unrelated file took free space down to 5 MiB. Ten seconds later it took all remaining free blocks. The recorder could release only its own preallocated space. Each row is one run per build.

| When the second write filled the volume | Full for | 2496 saved / 360 | 2501 saved / 360 |
| --- | ---: | ---: | ---: |
| Before driving | 70 s | 162 | 360 |
| Mid-drive | 56 s | 176 | 360 |
| Across drive closure | 55 s | 357 | 360 |

Build `2c8fdd7b3b98712c2eb0f7ec5c47b951c6cbafdf` (2501) uses the same 32 MiB anonymous reserve. It released 16 MiB at the first warning and the other half when the disk filled again. Every delivered reading was linked once. Both the drive and the charge closed, SQLite passed integrity and foreign-key checks, and maintenance refilled the reserve. The earlier losses include 198, 183 and two scheduled frames that could never be sent, respectively, plus one delivered frame in each of the last two scenarios. Counting only frames seen at the receiver would hide most of the impact.

This buys a limited amount of space. At zero free blocks on the first reading the recorder releases the full reserve. A continuing external writer can consume it. A reserve release still needs urgent operator attention.

Four independent repeats on 2501 saved 360 of 360 with no duplicate or incorrect delivered motion. They covered 5 MiB left, no free blocks, and writer stalls of six and 30 seconds. These tests do not establish a safe operating size for a VPS.

### What the phone can see after space returns

On 2509 we filled the store twice during each of four traces, covering the start of motion, mid-drive, drive close and charge close. All four saved 360 motion times exactly once, retained the twelve valid active charge readings and closed both sessions. The reserve refilled each time. SQLite integrity and foreign keys passed.

The last trace exposed a delivery delay. The local catalogue contained one charge and all 13 samples including the end reading. The 1.4 snapshot still lacked them at shutdown, 28 seconds after free space returned. Publication needed 536,936,448 bytes. The emergency reserve had released enough to keep recording, leaving 16 MiB free. The publisher correctly refused that request and scheduled another attempt after a minute.

Two more traces extended the observation by 70 seconds. We opened the compressed 1.4 packs every second for 96 seconds after space returned and compared their drive, charge, position and sample IDs with the catalogue. The full sets first matched **29 seconds** after release at drive close and **53 seconds** at charge close. Both still matched on shutdown. Do not infer client freshness from local recorder health.

## A returning client on a small volume

The PostgreSQL 18 replay starts with an existing client and checks ten expected answers after history changes. Both the reference build and 2495 offered a fresh base in place of changed rows at 8 GiB. Both passed at 12 GiB. The first problem was that Hub reserved the maximum temporary comparison space regardless of the history size. The source data and client expectations were unchanged throughout.

| Build | Smallest tested pass at that step | Change |
| --- | ---: | --- |
| `fbee929c5b48` | 4 GiB | Limit the temporary comparison database by available pages. Recheck the free-space floor before using the result. |
| `0961d3f5cba5` | 1,024 MiB | Admit one bounded output chunk at a time and cap the compressed output as it is written. |
| `42d13702ff22` | 704 MiB | After a mirror already exists, subtract the remaining shortfall from the changed-row and temporary spool limits and retry admission. |

At 768 MiB on the middle build, an open-drive update needed 872,559,488 bytes with 735,358,976 available. Hub kept its prior mirror and returned no change. A working old mirror can therefore mask an update that never arrived. The replay checks the new drive and changed values. It does not accept a successful HTTP response alone. The last build also passed at 768 and 1,024 MiB. All limits here apply to the whole disposable test filesystem, including PostgreSQL. A new installation still needs independent room for its initial base.

## Space during native recording

The continuous drive lasts 1,500 seconds at four moving frames per second. It is part of a longer run that includes parking and charging. The whole directory includes SQLite, WAL, packs and open deleted files, including the Hub reserve. Stopping Hub releases its 32 MiB emergency space. TeslaMate includes PostgreSQL. These development runs shared the host with other work. They isolate storage behaviour. Use the serial trials for comparisons of ordinary service costs.

| Recorder | Live at end, MiB | Sampled peak, MiB | Stopped, MiB | p95 PSS, MiB | Mean CPU, % of one core |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2475 | 70.30 | 70.30 | 19.75 | 66.24 | 4.29 |
| 2489 | 56.06 | 56.06 | 19.99 | 57.17 | 2.03 |
| 2494 | 49.08 | 49.08 | 13.06 | 66.34 | 2.04 |
| 2495 | 44.24 | 49.42 | 8.21 | 49.40 | 1.97 |
| 2508 | 44.24 | 50.30 | 8.22 | 47.41 | 2.03 |
| 2509 | 44.25 | 44.25 | 8.21 | 46.45 | 1.99 |
| TeslaMate | 65.81 | 65.81 | 65.96 | 282.83 | 1.08 |

All seven saved the 6,000 offered moving times. TeslaMate had one repeated motion time. Counting only the final SQLite file would miss much of the live use. A Linux reader now reuses a small prepared statement cache while checking the current database identity. A checkpoint can shrink the recycled WAL after a reader releases its pin. Closing a session lets SQLite reuse its open rows in the same transaction. This dropped the drive-close catalogue from 20,230,144 to 12,963,840 bytes.

Build `7c71f4bf3f933b1ddce66f70a177f88f10153aa9` (2495) reduced the catalogue to 7,884,800 bytes by omitting absent private fields. The matching payload also stored in the sync queue fell from 4,269,213 to 1,691,888 bytes. **2495 failed a compatibility test.** A terrain rewrite required the full position JSON, including siblings on later pages. The fix at 2501 keeps the smaller form for ordinary attached drive positions and restores complete JSON where a rewrite needs it. Both pack layouts continue to use their normal representations.

Build 2509 used 154 vehicle reads during this scenario against 79 at 2475 and 122 on TeslaMate. A separate 1,335-second run included just over 17 minutes parked followed by a drive and charge. P95 PSS was 38.25 MiB on 2509 and 280.71 MiB on TeslaMate. Live space at the end was 37.68 and 65.09 MiB respectively. The cost of the more frequent parked checks was 124 versus 32 vehicle reads and mean CPU of 1.55% versus 0.53% of a core. This matters for request budgets even if CPU is cheap.

### Repeated drives and charges

A 72-minute trace alternated twelve 220-second drives and twelve 75-second AC charges. All three versions below kept 10,560 distinct moving times, closed every drive and charge, and retained every valid active charging reply received. The endpoint includes the database, logs, packs and reserve. The growth column uses the first and last cycle boundaries. It covers SQLite alone on Hub and the PostgreSQL base directory on TeslaMate.

| Recorder | Live at end, MiB | Stopped, MiB | Database growth, MiB | Charging replies | Vehicle reads | p95 PSS, MiB | Mean CPU, % of one core |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2475 | 64.72 | 26.77 | 18.37 | 84 | 230 | 73.28 | 4.45 |
| 2509 | 53.64 | 17.63 | 10.75 | 90 | 361 | 65.32 | 2.36 |
| TeslaMate | 66.51 | 66.66 | 1.77 | 48 | 264 | 314.79 | 1.14 |

The initial advantage can hide a faster growth rate. PostgreSQL allocated another 16 MiB of write-ahead log between the first and last cycle. Hub's journal and delivery packs continued to grow with each trip. Measure both the working files and the data retained per drive. A short initial measurement alone cannot size long-term storage.

### Six hours of repeated drives and charges

All three products closed 60 drives and 60 charges. Each received and linked all 52,800 moving points with no duplicates or incorrect values. This was a single synthetic trace per product on different CPU pairs. Each cycle took six minutes. The frequent session boundaries put heavy pressure on publication. The absolute growth rate cannot predict a household’s daily use.

| Measurement | 2475 | 2509 | TeslaMate |
| --- | ---: | ---: | ---: |
| Median / p95 PSS, MiB | 79.66 / 95.89 | 51.14 / 66.73 | 306.52 / 320.40 |
| Live disk at end, MiB | 207.45 | 165.76 | 72.43 |
| Disk after stop, MiB | 169.57 | 129.74 | 72.58 |
| Live growth, MiB | 172.73 | 131.04 | 29.41 |
| Final 30 cycles, MiB per cycle | 3.250 | 2.624 | 0.123 |
| Mean CPU, % of one core | 5.39 | 3.30 | 1.12 |
| Valid active charge samples | 420 | 448 | 240 |

**Hub crossed above TeslaMate at cycle 21 and stayed above it.** Even without the 32 MiB reserve, the stopped store was much larger. In the final 30 cycles the Hub catalogue grew by 1.00 MiB and packs by 1.63 MiB per cycle. A flat WAL rules out a growing log as the main cause. TeslaMate lacked seven process memory samples. The disk series is complete.

On 2509, 366 files held for 121 earlier physical snapshots used 56.17 MiB. The 121 journal change packs used 1.64 MiB. Another 420 files totalling 9.61 MiB did not match a digest column in the table inventory. That inventory alone cannot establish they are safe to delete. Measure after the 24-hour retention period with returning readers and active offers before changing the policy.

Prioritise pack growth and history retained for returning readers. Then address duplicate position bodies in the catalogue. On the stopped 2509 copy, 53,755 position bodies matched journal payloads byte for byte. An in-memory experiment reconstructed all 54,387 revisions and checked rollback, replacement, update and deletion. The journal and its indexes took 29.28 MB after rebuilding. Sharing identical bodies and using a composite primary key without a separate row ID reduced that to 10.43 MB. This model requires protecting old values during every write, replacement and repair. It has no production migration.

A separate copy indexed only unpublished rows. With no pending work the index used 4,096 bytes instead of 3,117,056. The change wrote 3.15 MB to WAL and released pages for reuse. It did not shrink the database on checkpoint. The result held across empty, small and full backlogs for the checked claims, releases, completions and rollback. Keep migration overhead, real query plans, startup, backup and downgrade checks open. Neither model is included in 2509.

### Overnight AC and waking from sleep

The 2509 run lasted eight hours. It closed both drives and the seven-hour charge. The source supplied 44.1 kWh to the battery and 48.30 kWh at the grid. Hub recorded 44.1 and 48.31 kWh. All 2,509 offered active readings matched. It kept all 480 first-drive frames and 475 of 480 scheduled after wake. Five were never sent. The second drive measured 1.599 km against 1.609 km. PSS was 47.12 MiB at the median and 84.04 MiB at p95. Live disk ended at 42.89 MiB.

The earlier paired overnight run used 2491 and TeslaMate. TeslaMate recorded 44.1 and 48.28 kWh with all 1,261 offered charge samples. The fixture rejected a subscription at 26,294.051 seconds during simulated sleep. The strict comparison failed. Keep this trace for diagnosis only. It also had one missing and one duplicate timestamp after wake. Repeat before accepting a comparative overnight result. Inspect sleep request load separately. In simulated sleep 2509 made 1,344 vehicle-list calls over 45 minutes. These synthetic events cannot establish whether a real vehicle wakes.

### Checking the delivered records

A separate check opened the actual compressed packs after shutdown. It verified the file hashes, resolved each physical car key through the car row, converted timestamps and scaled values, and compared the resulting rows by ID with the materialised records. It checked matching repeated parents across chunks. Receipt, label and format-specific fields without a materialised counterpart have separate checks. This exercise does not run the phone.

On the twelve-cycle case at 2495 the compatibility history and the physical snapshot both matched 10,752 positions, twelve drives, twelve charges and 102 charging samples. The 6,101-position long drive matched both layouts too. On the separate parked trace the current compatibility packs included the final charge and its 13 samples. The 1.4 snapshot still lacked them at shutdown, about 44 seconds after the charge closed. The next periodic check was still pending.

### Normal time to publication

A successful close on 2509 signals the supervisor to check the existing coverage rules on its next pass. Several closes can share the check. A rollback sends no signal. The normal periodic check remains in place. We measured from the first observation of the closed row in SQLite until the session appeared in a decoded 1.4 pack. Four different start offsets on each build gave eight closures per build. The observer sampled once a second. Its longest interval including the probe was 1.022 seconds.

| Version | Shortest | Median | Longest |
| --- | ---: | ---: | ---: |
| 2508 | 5 s | 31.5 s | 55 s |
| 2509 | 3 s | 4 s | 4 s |

All eight traces saved all 240 moving times per trace. Both layouts agreed with the catalogue at each completed stop. These times exclude transfer to a client. Low free space still delays publication as shown in the [pressure check](#what-the-phone-can-see-after-space-returns).

### Offline recovery

On a stopped copy of the twelve-cycle case, the packaged backup command created a 17,239,075-byte encrypted bundle. The verification and restore commands ran with no access to the source data directory. A fresh destination had the same schema and passed SQLite integrity and foreign-key checks. Comparison covered 21,845 rows in selected tables, including all recorded trips, positions, charges and charge samples. All 145 pre-existing pack files matched. A fresh cursor key, changed signatures and regenerated receipts are expected. A restored client can need a new base. This test used a new disposable environment on the same machine. Separate off-host recovery, service configuration, credentials, pairing and live handback still need proof.

Further 2509 encrypted backups restored 21,845 selected rows and 145 original assets after twelve cycles, 7,125 rows and 67 assets overnight, and 109,387 rows and 925 assets after 60 cycles. The six-hour backup was 129,196,241 bytes. Its creation peaked at 201 MiB resident memory. Budget separate disk and memory for backups.

## Two-car history and the App reader

The position in App #1503 is now identified. In the synthetic PostgreSQL fixture, drive 1102 is still open. Its first point, 1303, belongs to car 101. Hub 2171 publishes this point as a standalone position with a null drive link. A fresh 2509 import holds it back with the open drive. No completed drive is missing. The other car shows the same behaviour for point 2303 and drive 2102. After the SQL closes the drives, both import paths deliver each position once, with the correct link. A test requiring every position to have a completed parent rejected the original case.

The producer was an extracted Linux package with its matching Rust test router. The consumers were the App core at `383e368e` and the saved `54d96a47` core. The fixture was `fixtures/history-recorder/two-car.sql` followed by both advances. A private pipe carried the paired requests and response bodies. This checks application data without a vehicle or a listening Hub.

| Published history | Maintained App with live capability | Saved App with live capability | Without live capability |
| --- | --- | --- | --- |
| 2171 | 1.8 | 1.9 refused, then 1.5 | 1.4 |
| 2509 fresh or after the source advances | 1.8 refused, then 1.5 | 1.9 | 1.4 |
| 2509 on the unchanged 2171 history | 1.8 refused, then 1.5 | 1.9 refused, then 1.5 | 1.4 |

These are the first successful manifests. A stable bootstrap can then move to 1.5 without fetching more packs. With identical source rows the upgrade kept the previous live and static checkpoint digests and the standalone open point. The last repeated import also preserved the checkpoint digests. Checkpoints can stay the same even when the migration reports `imported`.

Across 116 fresh mirrors the tests verified IDs, vehicle selection, drive and charge links, signed manifest digests, a second sync without downloading chunks, refusal after revocation and offline contents. Two further readers with sibling grants rejected the sibling route. Both resumed a four-chunk download with three left. A forced SQL abort at activation left no published rows or checkpoint. Both recovered from the verified chunks with zero further downloads. An interruption retaining chunks after activation left a usable mirror. Forced bootstrap fetched only the last chunk, matching the clean control.

Each fixture paired a fresh test device. An exploratory attempt to continue the previous mirror after replacing that pairing failed during signing key admission. Keep the installed same-pair upgrade, transport, full App, direct reader and device comparisons open. The SQL fixture cannot prove on-device upgrade traffic or timing.

## Build checks and limits

The frozen Linux candidate is [6500f914](https://github.com/magrathean-uk/tesatlas-hub/commit/6500f914137c44a8a1118f8ad9e8f21447f64710) on `dev/linux-recorder-dec21`. Hub main stayed at 2475. The release-mode package was extracted in private amd64 Linux labs. No release was created.

The locked build checks and strict Clippy passed. The library run passed 5,077 tests with 81 ignored. Another 259 integration, binary, CLI and interoperability tests passed. The isolated PostgreSQL checks included 23 small and 28 scale cases, native recording, a broken source, capture and budget tests. Replay passed ten cases at each of 8,192, 1,024 and 704 MiB. The first TLS journey needed the missing synthetic machine identity in the lab. It passed on rerun. The provenance check passed. Workspace-wide rustfmt still reports differences, including inherited formatting. Review on the early importer at `c5f76567` does not cover all later commits.

Keep the service, packaging, reader, rollback and live checks in the [plan](master-plan.md) open. A real switch requires separate approval and sole ownership of recording.

## Storage follow-up after 2509

The mutation journal keeps published revisions for recovery and readers. A second index used to duplicate every revision for a queue that only asks for unpublished work. The [storage change](https://github.com/magrathean-uk/tesatlas-hub/commit/b424e16c74ee8f98d583232920ac0563853cc146) limits that index to `published = 0` on new or empty journals. It leaves the records, compaction index, catalogue version 85 and history projection revision 7 unchanged.

An existing populated journal keeps its original index. Rebuilding it during startup could add a large scan and WAL write when space is scarce. The migration checks the known index definition and empty table again under the SQLite writer lock. An unknown index stays untouched. An interrupted replacement rolls back and can retry on the next open.

The first full run at `77e6d231` exposed two assumptions. A source digest change required a history decision, now appended to the ledger. The old credential fixture still held one journal row. The upgrade test now checks that row, its exact original index and every other schema object, then checks complete equality to a fresh schema after emptying the fixture journal. The five storage tests include a real publication, catalogue backup, failed index creation, rollback, claims and lower occupied bytes on a synthetic journal.

Keep every figure above tied to its measured revision. The index experiment on a populated copy estimates potential savings. A deployed populated journal will keep its existing index. Measure the new branch on a fresh store and a populated upgrade, including WAL, peak space, package restart, downgrade and encrypted restore. The larger target remains the retained packs.

The published development tip `b424e16c74ee8f98d583232920ac0563853cc146` matched the 2,820-file checkout on the Linux worker. The final run passed both previously failing checks and the five focused cases. The full library suite passed 5,082 with 81 ignored and zero failures. Locked check, strict Clippy across all targets and provenance passed. The separate PostgreSQL and full package comparisons above remain specific to 2509.

### Restart and downgrade on Linux

The development executable and the extracted 2475 executable each started on synthetic data in an isolated loopback network. Nine starts passed a health check and a clean stop. With the service stopped, the fixture inserted 54,387 published drive tombstones directly into SQLite. It then checked all nine fields of every row against an independently generated digest. All checks of database integrity and foreign keys passed. The system SQLite planner used the pending index for the first unpublished revision.

| Starting catalogue | Executable order | Final index bytes | Final catalogue bytes |
| --- | --- | ---: | ---: |
| New, filled after first start | Storage candidate, 2475, storage candidate | 4,096 | 11,583,488 |
| Empty on upgrade, filled after second start | 2475, storage candidate, 2475 | 4,096 | 11,583,488 |
| Already populated before upgrade | 2475, storage candidate, 2475 | 3,108,864 | 14,688,256 |

That saves 3,104,768 bytes (2.96 MiB) on a fresh catalogue for this fixture. The count matches the earlier position study, but the test used different synthetic rows. It measures stopped database files. It gives no credit for pack savings, service installation, live WAL, vehicle traffic or an in-place reduction on a populated journal. The macOS-only fresh install test ran zero cases on Linux and is excluded.

Seven Linux suites on the storage revision passed a further 259 tests. These included 185 binary tests, 30 CLI cases, 10 interoperability cases, eight restart and recovery cases, 18 lifecycle checks, five private network history cases and three encrypted import checks. The full-disk case kept every acknowledged commit and recovered. Encrypted backup, verification and restore passed with the development tools.

The private evaluation record `runs/linux-20261220-1856` named in the [handover](STATE.md#which-checkout-to-use) belongs to this page. It is not in this repository.
