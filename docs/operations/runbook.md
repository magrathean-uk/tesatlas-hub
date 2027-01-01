# Operate Tesatlas Hub

## Daily health

For a Debian package installation, run data and configuration commands as the
dedicated service account:

```sh
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml status
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml doctor
```

`status` is a bounded summary for you, not for publication. It leaves out place
labels, credentials and Tesla's ID of the car, but it shows the name you gave the
car (`displayName`), its `vehicleId` and `sourceCarId`, and the path of the
database, which can contain your account name. The `doctor` report shows
these too, with Tesla's ID (`teslaEid`) and any configured host name. Before you
share either output, remove those fields, every path, every host name and the
address in `tlsCertificateWarning`.

`doctor` validates database integrity,
credentials, TLS, collector readiness, and configuration. Neither command sends
a vehicle action. `status` works while the service runs. `doctor` cannot read a
database that the running service has written to since its last checkpoint and
then stops with a storage error, so stop the service first. For a certificate
that is about to end, `status` is enough: see `tlsCertificateWarning`.

### Continuous recorder progress

For an enabled `always_on` poller, inspect `status` and the
`recorder.freshness` log together. A responding API and an active lease alone
cannot establish that a car is being recorded. The local `recorderProgress`
summary separates the following signals.

- `heartbeatAtMs` and `leaseCurrent` describe the active collector lease.
  `accountState`, `consecutiveUnreachable`, `rateLimitedUntilMs` and
  `unreachableUntilMs` describe provider back-off. `availableBytes` estimates
  space available to the service on the database volume.
- On Linux, `lastLocalRecovery` records a new process taking over the same
  locked directory before the previous lease expired. Check `count` even
  after capture returns to normal. Compare the last `previousHeartbeatAtMs`
  and `replacedAtMs` with the observation timeline. These times bound a
  possible interruption. They cannot prove when capture stopped or whether
  a frame was missed. A short interruption may leave no downtime gap.
  The count excludes clean releases, expired leases and unverified changes
  of owner. A missing field gives no evidence of uninterrupted capture.
- Each entry in `vehicles` carries a Hub vehicle ID. Compare
  `lastObservedAtMs` (provider time) with `lastReceivedAtMs` (Hub receipt)
  and `lastDurableWriteMs` (local write time within the committed transaction).
  The last of these becomes visible on commit. It cannot measure the moment
  the disk finished syncing. Discovery and replaying an identical observation
  cannot move the write marker forward.
- An always-on Linux recorder also keeps a short trip with two or more
  measured positions and at least 10 metres of trusted odometer advance
  from its first position to its last. If only the end of a trip was
  observed, the last full parked reading can count towards the 10 metres
  within the same freshness limit as a longer drive. This requires two
  moving positions, odometer advance between recorded positions, a
  later full reading above the parked value and at least 10 metres of
  displacement. The recorder uses the odometer for distance. It adds
  no points or time before the first observed movement.
- Check `unaccountedMovement` even when the car is current or sleeping.
  The recorder warns when full readings show at least 10 metres of
  travel after parking that no drive accounts for. The next reading
  can be a parked car or the first point of a drive after a long sleep.
  An expired parked reading cannot establish which trip owns the
  distance. Compare `count` with the last check.
  The latest `previousAtMs` and `observedAtMs`
  bound the discrepancy. These are reading times. They cannot tell you
  the route or the number of journeys. Reconcile the interval before
  proceeding with a handover. Sparse stream readings do not establish
  this warning. No warning does not prove full coverage.
- Check `phase`, `hold`, `nextProbeMs`, `openDriveSinceMs` and
  `openChargeSinceMs`. `lastCompletedDriveMs` and `lastCompletedChargeMs`
  refer to completed local sessions. A missing time means there is no
  evidence for it. Upgrades start recording the new write and publication
  markers on the next qualifying commit.
- Compare `pendingChanges` and `oldestPendingRevision` with
  `lastLivePublicationMs` and `readerHeadSequence`. The latter is the
  sequence available to readers. Verify the reader's own checkpoint and
  routes separately before assuming it has caught up.

The watchdog checks each car every 30 seconds. It warns on `stalled`,
`clock_skew` and `quarantined` transitions. The log says
`recorder alert cleared` only when the car is current again: a car that goes to
sleep or offline, or is released from a hold, keeps its alert until new data
arrives. A new stall after such a time is warned about again. When a car with
an alert is put on hold, the log says once
`the car is on hold; the recorder alert stays`, with the `hold` (`paused`,
`service`, `removed` or `disabled`) and its reason, such as
`paused_persistent_failure`, and says it again when the reason changes.

For active capture, `staleAfterMs` allows two polling intervals plus 15 seconds
with a minimum of 60 seconds. A fresh observation from a different car cannot clear the
warning. Expect silence for a sleeping or offline car without an open
session. Check explicit holds and suspension deadlines before intervening.
The watchdog also reports a missing active lease after a start-up grace
period and an unchanged oldest pending revision for at least 60 seconds.
It logs recovery when progress resumes. Inspect the last committed records
and any provider restrictions before a restart. Keep one refresh owner.

A `recorderProgressError` means the separate diagnostic read failed.
The existing `recorderFreshness` field remains available. Windowed,
disabled and history-only configurations keep their existing reporting. The
watchdog never contacts the vehicle.

For Linux `always_on` polling, check the service log for
`prepared recorder reserve`, `released recorder reserve` and
`recorder reserve unavailable`. A running collector tries to hold 32 MiB
on the catalogue filesystem in an anonymous file. It needs at least
128 MiB available and will skip an allocation that would take a working
publisher below its two-pack minimum. The filesystem must support anonymous
files and real preallocation. The OS releases the allocation on process
exit. Below 8 MiB available, a collector write or heartbeat releases
16 MiB. Hub checks every recorder write while it holds the other half.
A second reading below 8 MiB releases the rest. If the first reading is
zero, or the file cannot be shortened, Hub releases all 32 MiB at once.
Only the heartbeat can refill an active reserve, at most once a minute.

Treat a release as urgent. Other writes can use the same space. Expand the
volume or free space outside the Hub data, then verify durable writes,
open sessions, reader progress and backlog separately. Leave the catalogue,
WAL, packs and recovery copies intact. `availableBytes` reports space
currently available, excluding any held reserve. Publishing may need more
free space than capture.

When a working stream drops without a closing handshake during a drive,
Hub may need more connection attempts for up to a minute. This applies
only after a stable session delivered new moving data in the last three
seconds. Repeated abrupt resets after subscription then have at most
2.5 seconds of scheduled wait. Connection setup can take longer. A
server close, refusal, back-pressure response or failed connection ends
the shorter schedule. Check both the stream and fallback readings when
assessing a gap. Reconnecting cannot recreate missed readings.

If the stream later supplies a missing moving position, Hub can still
add it to the same open drive within 15 seconds of its latest position.
This depends on the last 64 measured positions. Gaps longer than eight
seconds in the supporting motion history prevent the extended repair.
Hub leaves the latest reading and stream timestamp alone. A stop or an
uncertain transition can make even a recent position ineligible.

If a continuous polling tick fails to store a snapshot, the running
collector remembers its earliest failed receipt for that car. On a full
volume, the direct always-on recorder also holds up to eight failed poll
replies per car and sixteen in total in memory. If another writer prevents
the transaction from starting, the limit is 32 replies per car and 64 in
total. While a charging car has room in this queue, a busy writer alone
cannot extend the new retry delay beyond the longer of ten seconds and
the configured charging interval. Time spent waiting for the writer,
provider holds and existing waits can still delay a poll. Normal backoff
applies when the queue fills.

The recorder retries replies in order on the next discovery or full read
of that car, using the original sample and receipt times. If the disk fills
while waiting for a writer, replies already queued keep their slots.
A discovery can save pending readings before recording sleep, without
another poll. A process exit, a change of recorder or a change of vehicle
identity clears the buffer. Excess replies are lost. Check the gap even if replay succeeds.
A poll that could not run has no sample to recover.

Store backoff also blocks polling other cars. For an active drive or charge, the first
poll deadline missed during this wait starts a gap even if there was no
response to store. Sleeping cars receive no such alert. A successful tick
with a fresh snapshot or discovery for the affected car records an alerting
`hub_down` gap using local times. A process lost before recovery
can lose that pending evidence. Check the run-wide downtime record, service
log and source evidence as well. A resumed session cannot supply missing
measurements by itself.

Also inspect the Debian supervisor:

```sh
sudo systemctl status tesatlas-hub.service --no-pager
sudo journalctl -u tesatlas-hub -n 200 --no-pager
```

### Accepted car lists with the legacy sign-in

The running collector writes an `INFO` line, `legacy car list accepted` with
`status=200`, for the first car list that it accepts with the legacy sign-in.
That line has `login="first"`. The first such list after the stored
sign-in changes has `login="changed"`. Later lists with the same sign-in add no
line.

To print only these lines from the current service start on Debian, run

```sh
ID=$(systemctl show -p InvocationID --value tesatlas-hub.service)
[ -n "$ID" ] && journalctl _SYSTEMD_INVOCATION_ID="$ID" -o cat --no-pager |
  grep -o 'legacy car list accepted.*'
```

A renewal and a new sign-in can both produce a `changed` line. After a restart the Hub can write `first` again.
The line shows that the car list request was answered with HTTP 200 and that the
Hub accepted the list. It does not show that the Hub records the car. Use the
[recording check](#check-that-recording-has-not-stopped) for that.

If the check prints nothing, a `RUST_LOG` setting may have suppressed `INFO`
lines, the journal may no longer hold an older line, and the Hub may not yet have
accepted a list.

## Check that recording has not stopped

A sleeping car sends nothing, and `/healthz`, `/readyz` and `status` can all
look well while the Hub records nothing. `recording-check` tells the two apart.
It also says, separately, when drives that are recorded no longer reach the
paired phone, and when scheduled backups have failed or are late.
It applies to continuous recording on Linux (`mode = "always_on"`). It reads the
configuration, the database and, with scheduled backups on, the schedule's
record. It writes nothing, needs no network and works while the service runs:

```sh
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml recording-check
```

It prints one JSON line, with no ID, name, position, address, path or token:

```json
{"recording":"ok","reasons":[],"oldestContactAgeSeconds":240,"delivery":"ok","deliveryReasons":[]}
```

The exit status is 0 when `recording` is `ok`, `delivery` is neither `stalled`
nor `unknown`, and `backup`, if present, is `ok` or `waiting`. It is 1
otherwise: `recording` is `failed`, or `unknown` when the check could not be
made; delivery has stalled or cannot be read; or `backup` is `failed`,
`overdue` or `unknown`. `oldestContactAgeSeconds` is the
age of the last accepted contact of the car heard from longest ago. It is `null`
when some car has no usable contact time, and when the check stopped before it
looked at the cars.

From 30 days before the TLS certificate that phones pin ends, the line also
carries `certificateWarning`: `ends_soon`, `ended` or `not_yet_valid`. It does
not change `recording` or the exit status, so a timer that reports only success
stays quiet about it. Run `status` for what to do.

Each car is judged by itself. Cars you disabled are not judged. A car in
service is judged on its contact only, with the same limit, and never on what
it captures: the account list goes on naming it, so a healthy one passes. A
contact is any read of the car that the Hub stored, account list entries
included. An unchanged car is stored again at most every 15 minutes, so the
limit is 30 minutes plus the interval between account lists: 35 minutes with
the default settings, and longer with a longer `interval_seconds` or, in Fleet
polling, a longer `inventory_poll_seconds` or `state_poll_seconds`. The check can
therefore take that long to notice a stop.

| Reason | What it means and what to do |
|---|---|
| `not_always_on` | `[collector]` `mode` is not `always_on`. Set it to record continuously. |
| `collection_disabled` | `interval_seconds` is 0. Set a positive value, such as 300. |
| `fleet_telemetry_configured` | A Fleet Telemetry table is configured, which this check cannot judge. Remove it. The configuration loader refuses the table first, so a file that has one reports `config_unreadable`. |
| `collector_cadence_invalid` | A polling interval breaks a rule. `status` names it; correct it and restart. |
| `collector_absent`, `collector_stale` | No collector is running, or it stopped renewing its lease. Check the service and its log. |
| `no_stored_login` | No collector is running and the Hub has no stored login for the configured provider, so none can start. Sign in; on a server without a screen, [with any browser](collection-windows.md#sign-in-again-on-a-server-without-a-screen). |
| `collector_auth_terminal`, `collector_auth_sign_in_required` | Sign in again; on a server without a screen, [with any browser](collection-windows.md#sign-in-again-on-a-server-without-a-screen). |
| `collector_auth_waiting` | The sign-in is waiting and nothing is collected. Check `doctor`; a short wait clears by itself. |
| `collector_auth_configuration_error`, `collector_config_error` | A sign-in or account setting is refused. Check `doctor` and the configuration. |
| `collector_api_refused` | Tesla refused the Owner API. The Hub asks again by itself; see [A refused Owner API](#a-refused-owner-api). |
| `collector_provider_refused`, `collector_fleet_access_refused` | Tesla or the provider refused collection. Settle the cause, then run `collector retry`. |
| `collector_billing_suspended`, `collector_account_locked` | Settle it with Tesla. |
| `collector_cap_reached` | The monthly Fleet request cap is reached. Raise the cap or wait for the next month. If the host's date was corrected or the machine was paused, restart the Hub once the date is right: see [the Fleet month](../guides/configuration.md#fleet-polling-cadence-cost-and-cap). |
| `collector_fleet_refresh_outcome_unknown` | Reconnect the Fleet credentials. |
| `collector_stream_audit_failed` | A stream run ended on an audit failure. Check the log and free space. |
| `credential_store_error` | The stored credentials cannot be used. Run `doctor`. |
| `catalogue_unavailable`, `lifecycle_quarantined`, `published_content_unservable` | The database or its published data has a fault. Run `doctor`; see [Repair](#repair). |
| `no_car_recorded` | No car is being recorded. Check the sign-in and the car selection. |
| `car_removed` | A car is missing from the account list. Check the account. If it has left you, run `control settings --enabled false` (with `--vehicle-id` when there are several cars). |
| `car_paused` | The collector paused a car. Settle the cause, then run `collector resume`. |
| `contact_missing`, `contact_stale` | A car was never heard from, or not within the limit. Check the network, Tesla's service and the log. |
| `capture_stalled` | An active car stopped sending new data. See [Continuous recorder progress](#continuous-recorder-progress). |
| `capture_quarantined` | A car's recorded session is held aside. Run `repair` and check its report. |
| `clock_skew` | A stored time is ahead of this machine's clock. Check time synchronisation. |
| `low_free_space`, `free_space_unknown` | The data volume has 128 MiB or less free, or cannot be measured. Free space or expand the volume. |
| `config_unreadable`, `store_unreadable`, `read_failed` | The check could not be made. Run it as `tesatlas`, then run `doctor`, which also says why a configuration is refused. |

### Delivery to the phone

`delivery` says whether the newest closed drives and charges of every car that
is not disabled can be fetched, including a car with closed drives or charges
that was never published. It never changes `recording`. Once any device is
paired, every such car is judged, also one that no device may fetch.

| `delivery` | What it means | Exit status |
|---|---|---|
| `ok` | The Hub has detected no delivery delay. See the limits below. | 0 |
| `waiting` | A car cannot be fetched now, and not yet for more than 90 minutes. A publication under way looks like this. | 0 |
| `stalled` | A car has not been fetchable for more than 90 minutes, longer than the retries take. `deliveryReasons` holds `delivery_stalled`. | 1 |
| `no_paired_device` | No phone or other client is paired, so no car is read. | 0 |
| `unknown` | The check stopped before it looked, for a reason in `reasons`, or delivery could not be read: `deliveryReasons` then holds `delivery_unreadable`; run `doctor`. A car that is known to have stalled is still reported as `stalled`, with both reasons. | 1 |

`status` answers for each car, in `vehicles[].delivery`, also without a paired
device: `fetchable`, `reason` and `notSinceMs`, since when. A car with closed
drives or charges that was never published is not in `vehicles`; `status` lists
it under `unpublishedCars`.

A wait starts when the running service first notices it, never at the time a
drive or charge ended, which can be hours before it is sealed. It notices when a
publication ends or fails, and with continuous recording also after each seal of
new drives and charges and every five minutes. The physical head and the older (1.x) history each
keep their own start; when both wait, the answer is the older one. Until the
service has noticed a wait, `notSinceMs` is `null` and `delivery` is `waiting`.
A wait ends when the car is found fetchable. A lost pack file does not restart
the wait of a head that was already refused.

Only time that the service observed counts. When more than 15 minutes pass
between two looks, for example because the Hub was off or the clock was changed,
the start moves by that time. Without continuous recording the service looks
only when a publication ends or fails, so `notSinceMs` then moves forward.
A check made before the service's next look, just after an outage or a change of
the clock, can still count that time, so wait for the second failure.

A car can read as fetchable while a phone still lacks data. The check reads the
local history. It does not connect from the phone or check that the phone
accepts the certificate. Check `certificateWarning` even when `delivery` is
`ok`. If `status` shows `null` for `tlsCertificateExpiresAtMs`, the Hub could
not read the expiry date and cannot warn about it.

A closed drive or charge
that the Hub has not sealed yet, for example while the seal keeps failing, is
missing from the served head without being reported. In collection windows mode,
`status` can report a car as fetchable while the service refuses its head
because a window's handback has not reached the store. While any car streams, the
Hub puts off compacting an older (1.x) history that has many packs, so another
car's closed drive can be missing from that history until every stream stops;
the physical head is not affected.

The delivery check can also overlook a lost or truncated pack in the older
history, or damage that leaves a pack the same size in either history. If the
phone cannot fetch a car that reads as fetchable, run `doctor` and check the
service log for pack errors.

| `reason` | What it means and what to do |
|---|---|
| `head_refused` | The newest physical head is not served. A publication plans it, usually within minutes. If it stays, check the log for `physical 1.4 head refused` or for a missing or truncated pack file, then run `doctor`. |
| `head_not_planned` | A publication could not plan the head. It is tried again by itself. Check the log for the `handback publication` lines; free space and `doctor` come first. |
| `plan_restates_import` | A plan would change a drive or charge that came from an import, for example after you named a place where an imported drive began. Trying again gives the same answer. If the imported drive or charge had no place name, delete the new place; the next publication, for example after a service restart, then plans the head. Otherwise only a new import clears it, and a Hub that records the car itself takes none: report it. |
| `lineage_full` | The older (1.x) history of the car can take no more changes. They stay queued until a fresh base is published, which the service tries by itself. |
| `publication_failed` | Publishing the changes to the older (1.x) history keeps failing. They stay queued and are tried again. Check the log for `error_class`, check free space, then run `doctor`. |
| `not_published` | The car has closed drives or charges and no published history yet. Check the log for `publication of a vehicle failed` or `the first publication of a car failed`, then run `doctor`. |
| `fresh_base_refused` | That fresh base was refused: too large, or the stored history does not check. Run `doctor`; see [Repair](#repair). |

The service notes a failed or refused publication only while it runs. A Hub
whose service is stopped fails `recording` anyway.

With imported history and continuous recording, the first parked position that
the Hub records can temporarily make the imported head unavailable if that head
has not yet been planned alongside the Hub's own records. It can also become
unavailable when the recorder closes a period of coverage, because a head
planned for different coverage is not offered. While continuous recording is
active, allow the automatic retry to plan the head again. If the problem
persists, use the delivery checks above and follow the reported `reason`.

### Scheduled backups

With `[backup]` `enabled = true`, the line also carries `backup`, after
`deliveryReasons` and before any `certificateWarning`:

```json
{"recording":"ok","reasons":[],"oldestContactAgeSeconds":240,"delivery":"ok","deliveryReasons":[],"backup":"ok"}
```

The field is absent when scheduled backups are off. It never changes
`recording`, `reasons`, `delivery` or `deliveryReasons`.

The allowance below is a quarter of `interval_hours`, at least 1 hour and at
most 6 hours.

| `backup` | What it means | Exit status |
|---|---|---|
| `ok` | The last backup succeeded in time. | 0 |
| `waiting` | The first backup is still to come, within the allowance after the Hub started with the schedule. | 0 |
| `failed` | At least one scheduled backup has failed since the last good one. Cancelled runs and failed manual runs do not count. | 1 |
| `overdue` | No failure is recorded, but no backup succeeded within the interval plus the allowance, or no first one within the allowance. | 1 |
| `unknown` | The Hub was not restarted after the schedule was set, the schedule's record is missing or unreadable, or its time is ahead of the clock. | 1 |

For `failed` and `overdue`, ask the running service for the cause:

```sh
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml backup-status
```

- `failed`: read `lastFailureCode` and `lastFailureMessage`, and correct the
  cause. The message is gone after a restart; the code stays.
- `overdue`: look at `configured`, `running`, `waitingFor`, `paused`, `blocked`
  and `nextRunMs`. If the service does not answer, start it.
- `unknown`: restart the Hub, which is needed after setting a schedule. If the
  word stays, check the machine's clock and `backup-status`.

A schedule that you turn on again after a long pause is `overdue` until its
first backup is done, or `failed` if its last scheduled run before the pause
failed. `failed` and `overdue` end with the next good backup. To make one
without waiting for the schedule, run `backup-now` in place of `backup-status`.
A backup into another folder with `--destination` does not count.

A passing check says nothing about whether a backup can be restored. Verify a
copy you rely on with
[`verify-backup`](backup-and-recovery.md#create-and-verify-a-data-backup).

### Run it every five minutes

The Debian package ships `tesatlas-recording-check.service` and
`tesatlas-recording-check.timer`. It never enables the timer. The timer runs the
check every five minutes. After a passing check, and only then, the service
calls the address of a monitor on another machine. Let that monitor raise the
alarm when two reports in a row are missing. It then also notices a dead
machine, a lost network and a stopped timer.

A mirroring Hub always fails this check, so enable the timer only once the Hub
records. The steps run as `root`.

1. Make sure that `curl` is installed. The package recommends it but does not
   require it:

   ```sh
   apt install curl
   ```

2. Create the file for the address, readable by `root` only, and then edit it.
   The first command empties a file that is already there:

   <!-- journey: check-monitor-file -->
   ```sh
   install -o root -g root -m 0600 /dev/null /etc/tesatlas-hub/recording-check-monitor.conf
   nano /etc/tesatlas-hub/recording-check-monitor.conf
   ```

   It must hold exactly one line, in `curl`'s configuration format, with your
   monitor's https address:

   ```text
   url = "https://monitor.example/ping/YOUR-CHECK"
   ```

   Treat the address as a secret: whoever has it can silence the alarm. The
   unit hands the file to `curl` as a systemd credential, so the address is
   never on a command line.

3. Run the check once by hand. Then look at the journal, and at the monitor for
   the report:

   <!-- journey: check-once -->
   ```sh
   systemctl start tesatlas-recording-check.service
   journalctl -u tesatlas-recording-check.service -n 20 --no-pager
   ```

4. Enable the timer:

   <!-- journey: check-enable -->
   ```sh
   systemctl enable --now tesatlas-recording-check.timer
   ```

In the monitor, expect a report every five minutes and allow one to be missed,
so that two failures in a row raise the alarm. A restart or a short wait can
fail one check. Test the alarm once: run
`systemctl stop tesatlas-recording-check.timer`, wait for the monitor to raise
it, then run `systemctl start tesatlas-recording-check.timer`.

A stop of contact can itself take the limit described above to show. A failed
backup is seen at the next check.

Only success is reported. Nothing about the car, the machine or the reason is
sent, although the monitor does see the connection's IP address. The reasons
stay in this machine's journal.

These failures come without a reason from the check. The journal shows only a
status, because `curl`'s own messages could name the monitor:

- `status=243/CREDENTIALS`: the monitor file is missing.
- `status=203/EXEC`: `curl` is missing.
- Any other status in the line `Control process exited` is the exit code of
  `curl`. The usual ones are 1 (the address is not https), 2 (the file does not
  hold the line above), 6 (the monitor's name cannot be resolved), 7 or 28 (it
  cannot be reached), 22 (it refused the report) and 60 (its certificate is not
  trusted). `Main process exited` is the check itself, whose line says why.

In all these cases nothing is reported, and the monitor raises the alarm.
`systemctl list-timers tesatlas-recording-check.timer` shows the timer's state.

A monitoring agent can run the `recording-check` command as `tesatlas` instead,
and alarm on two non-zero exits in a row.

#### Hand-written units

Units of the same names in `/etc/systemd/system` take precedence over the
packaged ones, so a timer that you made by hand goes on unchanged. To change
over to the packaged units, run:

```sh
systemctl disable --now tesatlas-recording-check.timer
rm /etc/systemd/system/tesatlas-recording-check.service
rm /etc/systemd/system/tesatlas-recording-check.timer
systemctl daemon-reload
```

Then follow the steps above. Step 2 creates the monitor file, with the address
from your old service, and step 4 enables the timer again.

### A refused Owner API

`collector_api_refused` means that Tesla refused the Owner API. The Hub checks again
by itself, with one car list after 10 minutes, another an hour after that and then
one every 6 hours, and resumes collection when Tesla answers. If the first check goes
out 4 hours or more after the refusal, the next one is 6 hours later. A short fault
therefore costs minutes of recording, and there is nothing to do but wait.

`tesatlas-hub collector retry` asks at once, unless the Hub asked for the list in the
last hour, so it does nothing for the hour after the 10-minute check. A retry made
before that check takes its place, and the next check is then an hour later: during
a brief fault, waiting is quicker.

A refusal that comes back within 6 hours of a recovery waits 6 hours for its first
check, which is at most 4 checks a day once that rhythm has set in (5 in the first
24 hours). The most comes from a refusal that returns just after those 6 hours,
with Tesla refusing the 10-minute check and accepting the next one each time: 8
checks in 24 hours. Your own retries are not in these numbers. A check that is
answered 401 may be sent once more after the sign-in is renewed, and a check repeated
because of a store failure or a crash is outside the numbers too.

If the sign-in service itself refused, or the account is signed
out, nothing is asked: sign in again. While `status` asks you to sign in again but
the access token still works, the checks go on with that token. The log line
`owner_api_resumed` marks the recovery. See
[When collection stops or a car is held](../guides/configuration.md#when-collection-stops-or-a-car-is-held).

## Start, stop, and restart

On Debian, service-management commands require administrator authority:

```sh
sudo /usr/bin/tesatlas-hub service status
sudo /usr/bin/tesatlas-hub service start
sudo /usr/bin/tesatlas-hub service stop
sudo /usr/bin/tesatlas-hub service restart
```

An intentional stop is a stable stopped state. It stops new collection, closes
Tesla streaming, stops the HTTP listener, and waits only for the bounded
shutdown grace period. If a token exchange with Tesla is running, the stop waits
until the answer is stored, at most 65 seconds, because Tesla sends it only once.
The service definitions allow at least 90 seconds; do not end the process by hand
before that.
It does not delete history.

`control sign-out` and `control rotate-credential-key` need the Hub stopped.
`control sign-out` leaves it stopped; a rotation needs it stopped only for a
moment.

On Debian, stop the service as an administrator, run either command as the service
account and start the service again:

```sh
sudo systemctl stop tesatlas-hub.service
sudo runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml control rotate-credential-key
sudo systemctl start tesatlas-hub.service
```

On Debian, the package ships only the Hub unit, so the Hub service command is the
whole lifecycle control.

## Take a period of history out

Use this to keep the drives and charges of a period, for example before you end
a trial of the Hub. On a Debian package installation, write to a folder that the
service account can create:

```sh
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml control export-history \
  --from 2026-01-01T00:00:00Z --to 2026-02-01T00:00:00Z \
  --output /var/tmp/tesatlas-export
```

The service can keep running. Before you start:

- Have free about three times the size that `positions.csv` will have, over
  and above the 512 MiB below which the command stops. The GPX files and a
  temporary sort need room too, and while the export runs the database cannot
  reclaim its write-ahead log.
- Do not stop, start or restart the Hub, and do not open or close a collection
  window, until the export has ended. Nothing prevents it, but the export reads
  one snapshot of the database: on macOS a start can then fail because the Hub
  cannot empty its write-ahead log, and on any system a stop can end with an
  error for the same reason. Start the Hub again when the export has ended.

The files are described in the
[command-line guide](../guides/cli.md#export-a-period-of-history). The system
can delete old files in `/var/tmp`, so straight away copy the folder, as root,
to a place of your own, and check the copy against the sums in
`manifest.json`:

```sh
cp -a /var/tmp/tesatlas-export /root/tesatlas-export
cd /root/tesatlas-export
python3 -c 'import json; [print(f["sha256"], f["name"], sep="  ") for f in json.load(open("manifest.json"))["files"]]' | sha256sum -c
```

If it reports drives without their whole track, see
[Tracks of imported drives](../guides/cli.md#tracks-of-imported-drives).

If the command reports open sessions, close them and export again into a new
folder. A drive or charge closes by itself when the Hub sees it end. To close it
without waiting:

- With collection windows, run `tesatlas-hub window close`.
- With always-on collection, stop the service, set `mode = "windows"` or switch
  the Hub to history-only, and start it once. See
  [Always-on collection](collection-windows.md#always-on-collection-linux).
- A drive or charge that was still open in the source when a history-only Hub
  imported it closes with a later import, after the source has finished it.
- A charge reading that the summary calls held is settled by the next reading
  from the car.

## Upgrade

For a Debian package installation:

1. Close the collection window, wait for `window status` to report `closed`,
   and export recovery credentials through the running Hub.
2. Verify the new source tag, exact version, notices, and locally built package.
3. Stop Hub, then create, verify and retain an offline data backup and the
   separately exported recovery credentials.
4. Install the new package.
5. Run `doctor` and `status` before resuming collection.

Package admission fails before mutation where possible. Once a forward database
migration begins, the new service remains stopped on failure instead of
restoring an older, schema-incompatible binary.

## Repair

For a Debian package installation:

```sh
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml repair
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml doctor
```

Repair validates the catalogue and packs, reports quarantined sessions,
removes orphaned packs and clears the sealed successors of ended bearer-rotation
grace windows. Back up before repair and preserve diagnostic output.

## Incident response

If credentials or a paired bearer may be exposed:

1. stop Hub;
2. revoke the affected paired device or provider tokens;
3. preserve redacted logs and exact version information;
4. rotate credentials (see [Start, stop, and restart](#start-stop-and-restart));
5. run `doctor` before restart;
6. report a product vulnerability privately under the [security policy](../../.github/SECURITY.md).
