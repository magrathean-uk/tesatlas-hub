# The package on a clean Debian machine

This is step 4 of the [plan](plan.md#before-the-car), and the proof of step 5. One
package ran as the real service on fresh Debian 13 amd64 guests on 1 and 2 January
2027. Everything was synthetic: the car, the recorder's PostgreSQL, the login and the
backups. **Every point passed.**

## What was tested

| | |
| --- | --- |
| Package | `2026.36.2-1+build2594.kdfmpiclfpeojgfnpepfjlelhhnophamhldiekoj`, amd64 |
| Source commit | `a35cf82b5f4e965df4f59b4b77def70c7b384ae9` |
| SHA-256 | `7d056ba1dabdb38da0754f767c8df2ed3f6b4e2633d394d83d379b931ee1f81c` |
| Earlier package | Commit `ef45051d`, the last of `main` before 14 December 2026; SHA-256 `5fb8e6cf36fc0ffc6168222cb1e45e7d993e02bab64b9b8d161f1b844f6f30a9` |
| Guests | The official Debian 13 cloud image, checked against its published SHA-512, under software emulation with 6 virtual processors and 4 GiB |

Both packages were built by the recipe in
[Build from source](../guides/build-from-source.md#debian-core-package) with Rust
1.101.0. Which commit the installed Hub was built from is not known. The earlier
package stands for it by its date.

**No test door.** The package has no setting for Tesla's addresses, and it needed none.
The guest's hosts file named the stand-in for the sign-in service, the Owner API and
the stream, and the guest trusted the test's own certificate authority. The shipped
program then signed in, polled and streamed as it would with Tesla. So nothing here
rests on a test build.

## Result of each point

Two scripts ran, each from start to end without a stop, and no check failed:
`scripts/test-linux-history.sh` (123 checks) and `scripts/test-linux-recording.sh` (86 checks).

| Point | Result | What was seen |
| --- | --- | --- |
| 1. Clean install, mirror, pair, read | Passed | The guide's commands as written. One car of two, its drives, charges and routes on the paired client |
| 2. Upgrade from the earlier package | Passed | A configuration with the import table's earlier name is refused, the earlier Hub runs on and nothing is lost. After the rename the upgrade works, the client stays paired and the history is rebuilt once. Both builds use data schema 85 |
| 3. Switch to recording, and back | Passed | Each step of the [switch guide](../operations/switch-to-recording.md) showed what it must show. Three routes waited and arrived. The take-over refused while another client was connected, then sent nothing. The login was renewed once. A drive and a charge were recorded. After the way back the recorder's next drive arrived too |
| 4. Faults while the car drives | Passed | `kill -9`, a reboot, 150 seconds without network and a full disk each left one drive, not two, and recording went on by itself. No one-time token was sent twice, and no command was sent |
| 5. Scheduled encrypted backup, restored on a second guest | Passed | The same drives, charges and routes, read by a newly paired client. That Hub did not record and sent nothing to Tesla |
| 6. Alarm within 15 minutes | Passed | Lost login 11.0, failed backup 8.6, stopped service 11.0 minutes after the fault, each cleared by itself after the repair |
| 7. Rollback, removal, purge | Passed | In place, with the recorded drives kept, and with the backup made before the upgrade. Removal and purge keep the data |

The alarm is raised by the monitor, 11 minutes after the last good report. The stand-in
did that here; the owner's monitor needs the same rule. The times of the lost login and
the stopped service start just after a good report, which is the slowest case. A failed
backup is counted from the moment the check first saw it.

Not every stop is seen that fast: when only the contact with the car ends, the check
itself can take [35 minutes](../operations/runbook.md#check-that-recording-has-not-stopped)
to notice.

## What the owner has to know for the upgrade

**A Hub build reads one recorder release only.** The earlier package reads 4.5 and
refuses 4.6.0. This package reads 4.6.0 and refuses 4.5. Both go on serving the history
they have. So the recorder must be on 4.6.0 when the Hub is upgraded, and after a
rollback the earlier Hub takes in nothing new from it. See
[Upgrade](../releases/upgrade.md#recorder-460-history).

## Faults found and corrected

- After a refused upgrade, the package and the guide named `apt install --reinstall`.
  apt stops there with `No file name for tesatlas-hub`. Both now name `dpkg -i`.
- The way back with a backup left the phones' certificate behind, and a Hub that
  listens on the network then did not start. The guide now keeps it.
- A recorder of another release was reported only as `import_failed`. It is now
  `source_schema_unsupported`.
- The install test expected a restored copy to have no more rows than the original. A
  restore adds one on purpose: a fence against sign-ins of before the restore.

## Not run

- A real car, a real login, a real recorder and the installed Hub.
- ARM64, and a machine with hardware virtualisation or a slow disk.
- A long history. These had three imported drives, so the duration and the space of the
  one-time rebuild are not measured here.
- The stand-in answers as the Hub's own tests expect Tesla to answer. What Tesla really
  does is for [the trial](status.md#what-only-a-real-car-can-prove).
- Sleep over hours, a renewal of the login after its normal 8 hours, and address lookup.
- Whether an interrupted rebuild resumes where it stopped, and whether stale stable rows
  clear themselves after a downgrade. The client read the same history after going back
  and upgrading again, which says nothing about those rows.
- A power cut. The guest was rebooted in order, and the process was killed.

## Run it again

See [the guide of the guests](../../scripts/vm/README.md#without-a-way-out). The run
takes about two hours on a machine without hardware virtualisation.
