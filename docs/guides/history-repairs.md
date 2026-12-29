# History repairs

Hub can fill gaps in a car's drive history using trips it already holds. A
repair changes only Hub's own history. It sends nothing to Tesla, and every
repair can be undone.

**Imported history cannot be repaired yet.** A repair needs every position of the
drives it joins in Hub's own store. An import keeps the positions of its drives in
the published history files instead, so Hub refuses those repairs and changes
nothing. The check then says that it found gaps but cannot repair them.

## The commands

Each action is a verb of `tesatlas-hub repairs`, forwarded to the running
service. Every verb except `job` takes `--vehicle <uuid>`, and each prints one
JSON line.

```sh
tesatlas-hub repairs summary --vehicle <uuid>
tesatlas-hub repairs check-now --vehicle <uuid>
tesatlas-hub repairs job --job-id <n>
tesatlas-hub repairs automatic --vehicle <uuid> on --phone-witness
tesatlas-hub repairs automatic --vehicle <uuid> off
tesatlas-hub repairs attest --vehicle <uuid> --drive-ids 12,13,14
tesatlas-hub repairs protect --vehicle <uuid> --entity drive --entity-id 12
tesatlas-hub repairs undo --vehicle <uuid> --batch-id <n>
tesatlas-hub repairs retry --vehicle <uuid> --component-key <64 hex digits>
```

`check-now` and `undo` start a job and print its receipt; follow it with
`repairs job`. When a check found gaps and refused them all, its `outcome` is
`refused`, and `refused` counts the drives by reason, for example
`samples_not_materialised` for imported history. The other verbs print their
result directly. One job runs per car at a time; while one does, a second is
refused `repair_busy`, so try again in a moment. The
[command-line guide](cli.md) covers the general options.

- `check-now` runs one repair pass for the car.
- `automatic` switches the monthly check on or off. Switching it on needs
  `--phone-witness`, which records that a phone has shown the repaired history
  correctly.
- `attest` marks drives you have not edited, so a repair may rely on them, up to
  512 at a time.
- `protect` keeps one drive or position out of every repair.
- `undo` reverses one repair. Give a batch number with `--batch-id` or a
  64-character component key with `--component-key`.
- `retry` lifts the hold on a set-aside repair, so the next check looks at it
  again.

## What the summary shows

| Field | Meaning |
| --- | --- |
| `schedule.automatic` | Whether the monthly check is on. |
| `schedule.nextRunMs`, `schedule.lastRunMs` | When the next pass is due and when the last one ran. |
| `planned` | Repairs Hub has worked out and not yet applied. |
| `active` | Repairs in force now. |
| `undone`, `superseded` | Repairs you undid, and repairs replaced by a later one. |
| `suppressed` | Repairs Hub is not retrying until you ask it to. |
| `protected`, `attested` | Drives and positions you protected, and drives you attested. |
| `indexed`, `runningJob` | Whether the car's history is indexed, and a job that is running. |
| `schedule.lastOutcome`, `schedule.lastFailure` | The result of the last check, and why one did not finish. |
