# Always-on recording with the legacy login · 24–25 December 2026

**TeslaMate remains the only live recorder.** On 24 December the owner set the order of the aims: first the Hub records with the legacy login, and that works; then Fleet Telemetry with collection similar to TeslaMate for at most about 10 dollars a month. The legacy login must never be used at two endpoints. This page holds the evidence for the first aim. Everything below comes from synthetic cars and stand-ins for Tesla on one Linux laboratory machine. No real car, account or live service was used.

## What changed on main

| Change | Revision | What it gives |
| --- | --- | --- |
| The Linux work joined with main | `bc47b600` (#406) | One base. It replaces the development branches of 20 and 21 December |
| Always-on recording made ready for a real car | `ae6f9c68` (#407) | See the list below |

The second change holds seven subjects:

- The publication lock is released at once when its holder ends.
- During sleep the Hub asks for the vehicle list every 30 seconds, not every 2 seconds.
- `recording-check` tells “asleep and fine” from “recording has stopped”.
- The log names the rule that opened or closed a charge.
- The Hub comes back by itself after a passing refusal, an empty vehicle list or a corrected clock.
- The owner can sign in again with the legacy login on a server without a screen.
- An import, a rebuild or a hand-back that cannot fit on the disk is refused before it changes anything.

## Laboratory results

`bc47b600` is package build 2487. `ca771d49` is the last joined commit before the merge of #407; main differs from it by three comment lines and two ledger digests. Another project kept most processors of the machine busy, so times and processor figures are not a fair comparison. Memory, disk and record counts are.

| Test | Main `bc47b600` | `ca771d49` | TeslaMate 4.5.0 |
| --- | ---: | ---: | ---: |
| Six hours, 60 drives and 60 charges: points kept of 52,800 | 52,800 | not run | 52,800 |
| The same run: median PSS, MiB | 73 | not run | 321 |
| The same run: disk growth per drive and charge, MB | 0.99 | not run | 0.13 |
| 72 minutes, 12 drives and 12 charges: points kept of 10,560 | 10,560 | 10,560 | not run |
| Three minutes asleep: vehicle lists | 89 (2509) | 6 | 6 |
| Eight forced stops: sessions split in two | 0 | 0 | 4 |
| Two cars at once, three rounds: points kept | all | all | all |
| The same rounds: active AC charge readings | 12 | 12 | 7 |

A clean Debian 13 machine passed the whole path with `ca771d49`: install, import, pairing, upgrade from the previous package, reboot, encrypted backup, restore, always-on recording, sign-in at a hidden prompt, and going back to the previous package with its data.

Large history, 12.35 million positions, main `bc47b600`, 3 GiB limit, no process killed for memory. All positions equalled PostgreSQL in all three layouts each time.

| Pass | Time, s | Peak working space, GB | Kept, GB |
| --- | ---: | ---: | ---: |
| First import | 4,025 | 15.3 | 2.66 |
| The same source again | 2,196 | 14.5 | not recorded |
| Two rows corrected | 7,213 | 19.1 (23.8 on 2509) | 3.3 |

## What is still open

- **Disk growth.** The Hub needs about 7.5 times the disk of TeslaMate for each drive and charge. About half of the database after 60 cycles is the change journal for paired phones, which was not pruned within six hours. At four drives and one charge a day the growth is an estimated 1 to 1.5 GB a year.
- **The first points after waking.** Not repeated since [2509 missed five of 480](linux-recorder-20261220.md#overnight-ac-and-waking-from-sleep).
- **One split charge.** One real charge was once recorded as several, and the cause is not proven. The case is private; ask the owner. The log now names the rule that closed a charge, so a new case can be explained.
- **Matched trials.** The six rotations per workload that the [Linux engineering gate](master-plan.md#linux-engineering-gate) asks for were not repeated on this code.
- **A real car.** How Tesla answers a vehicle list every 30 seconds during sleep, how soon the first real point comes, and whether a real charge stays one charge. Only a supervised day can tell, and that day is the owner's decision.
