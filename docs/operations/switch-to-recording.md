# Switch from mirroring to recording (Debian)

This is the ordered procedure for a Debian Hub that mirrors another recorder and
is to record the car itself from now on, and the way back. The
[migration guide](../releases/migration.md) explains the single steps, their
refusals and the key that the take-over needs. It calls the other recorder the
source application.

Read the whole page before you start. Do the steps in order, and do not go on
until you see what the step says you must see.

**The point of no return is the first start in [step 6](#6-start-the-recording-hub).**
Until then, the other recorder's stored Tesla login is untouched, nothing starts
a program that would use it, also not a reboot, and you can undo every step.
From then on, the Hub has refreshed that login, so the other recorder's copy may
no longer work: to use it again, you sign in to Tesla in that recorder again.

**If you stopped part way,** do not begin again at step 1 without looking. When
you stopped in step 3, run `systemctl stop tesatlas-hub.service` and do step 3
again. When the recording Hub has been started (step 6), go on with step 6 or 7, or
[go back](#go-back). When the configuration is changed (step 4) but the Hub not
started, go on with step 5, or run `hub control sign-out` and undo step 4.

## Before you start

- **The Hub holds one car.** This procedure was not tried with more. A mirroring
  Hub keeps only the car imported last up to date, and once the Hub records it
  refuses every import.
- **Some older routes may stay behind.** A mirroring Hub copies the positions of
  imported drives in the background, and a recording Hub reads none from the
  recorder. A drive whose positions are not there by then answers `503` in the
  HTTP API, and its exported track is `not held`. Keep the recorder's database.
- The Hub is a working history-only Hub, set up with the
  [Debian guide](../guides/install-debian.md), and `hub status` shows
  `historyFreshness.outcome` as `current`.
- Commands run as `root`, with `hub`, `SOURCE_URL` and `CAR_ID` set as in
  [the guide](../guides/install-debian.md#choose-the-settings).
- You have the other recorder's encryption key and its own database role and
  password. See [Command-line take-over](../releases/migration.md#command-line-take-over).
- You have a [verified backup](../releases/upgrade.md#upgrade) of the Hub.
- You have time for step 3. A Hub that records reads nothing more from the other
  recorder, so the Hub first fetches the routes of the drives that the last
  import brings, and a long history takes a while.
- **The phone certificate has enough time left** for the days around the switch.
  A paired phone stays paired, and the listener and certificate do not change. A
  certificate lasts 397 days, and `hub status` shows when it ends. You can renew
  it with [the guide's steps](../guides/install-debian.md#renew-the-certificate)
  before you start or after step 7, not in between: they restart the Hub. Each
  phone then pairs again.

## 1. Stop the other recorder

Start only when the car is parked and not charging, and the phone shows its last
drive or charge. **What the car does from now until [step 7](#7-check-that-it-records)
passes is recorded by nobody.** A drive or charge that is still open all the same
is carried over: the Hub goes on with it if the car is still driving or charging,
and otherwise closes it, possibly short of its real end.

Stop the other recorder, its dashboards and every other client of its database,
and stop whatever starts them again at boot or after a failure. Keep PostgreSQL
running. With Docker Compose, on the recorder's machine and in its folder, first
note each container's restart policy, which you need to undo this. Note it once:
when you repeat this step, it already shows `no`.

```sh
docker compose ps -aq <recorder service> <dashboard service> |
  xargs docker inspect -f '{{.Name}} {{.HostConfig.RestartPolicy.Name}}'
```

Then stop them and keep them stopped:

```sh
docker compose stop <recorder service> <dashboard service>
docker update --restart=no $(docker compose ps -aq <recorder service> <dashboard service>)
docker compose ps -aq <recorder service> <dashboard service> |
  xargs docker inspect -f '{{.Name}} {{.HostConfig.RestartPolicy.Name}} {{.State.Status}}'
```

**You must see** `no exited` for each. Do not run `docker compose up` from now
on: it starts them again.

For a recorder that runs as a systemd unit, note `systemctl is-enabled <unit>`
once, run `systemctl disable --now <unit>`, and **you must see** `inactive` from
`systemctl is-active <unit>` and `disabled` from `systemctl is-enabled <unit>`.

**Undo:** [start the other recorder again](#start-the-other-recorder-again).

### Start the other recorder again

With Docker Compose, give each container the policy that you noted, then start
it:

```sh
docker update --restart=<noted policy> <container>
docker compose start <recorder service> <dashboard service>
```

For a systemd unit, `systemctl enable --now <unit>`, or `systemctl start <unit>`
if it was not enabled.

## 2. Stop the Hub

<!-- journey: switch-stop-hub -->
```sh
systemctl disable --now tesatlas-hub.service
systemctl is-active tesatlas-hub.service
systemctl is-enabled tesatlas-hub.service
```

**You must see** `inactive` and `disabled`.

**Undo:** `systemctl enable --now tesatlas-hub.service`, then
[start the other recorder again](#start-the-other-recorder-again).

## 3. Import the history a last time

First check, as the database owner, that no client is left. With Docker Compose,
on the recorder's machine:

```sh
docker compose exec -T <database service> psql -U <database owner> -d <database> -c \
  "SELECT usename, application_name, client_addr FROM pg_stat_activity
   WHERE datname = current_database() AND pid <> pg_backend_pid()
     AND backend_type = 'client backend'"
```

Without Docker, give the same query to
`runuser -u postgres -- psql -d <database> -c`.

**You must see** `(0 rows)`. A row is a client that can still write: stop it.

Then, on the Hub, while the configuration still says history-only:

<!-- journey: switch-last-import -->
```sh
hub migrate --source "$SOURCE_URL" --car-id "$CAR_ID" \
  --postgres-password-file /etc/tesatlas-hub/source-password \
  --online-snapshot --history-only --accept-schema-evidence
```

**You must see** `"status":"imported"`. A `skippedOpenDrives` above 0 is not a
fault by itself: it also counts old drives that the recorder never closed. Once
the Hub records, it refuses to import from this source again.

The import stores no routes: the positions of its drives are still only in the
other recorder's database, and a Hub that records reads nothing more from it. Let
the Hub fetch them now. Leave the configuration history-only, the other recorder
stopped and PostgreSQL running, and start the Hub. Use `start`, not `enable`:

<!-- journey: switch-fetch-routes -->
```sh
systemctl start tesatlas-hub.service
hub status
```

Run `hub status` again until **you see** `importedDriveRoutes.waiting` at 0 for
the car in `vehicles`, and `historyFreshness.outcome` as `current`. The Hub
fetches in passes, about one a minute, newest drives first, so a long history
takes many of them. Then stop it:

<!-- journey: switch-stop-again -->
```sh
systemctl stop tesatlas-hub.service
systemctl is-active tesatlas-hub.service
```

**You must see** `inactive`.

Beside `waiting`, `importedDriveRoutes` can count drives that no waiting brings:
`tooLarge`, over the limit for one drive, and `merged`, which the import joined
with a drive that the Hub had collected. They stay as they are and do not stop
the switch. If `heldBy` says `drive_repair`, or `waiting` no longer falls, you can
stop the Hub as above and go on with `--accept-missing-routes` in step 5. Those
drives then stay without a route unless the Hub goes back to mirroring.

**Undo:** nothing to undo. `systemctl enable --now tesatlas-hub.service`, then
[start the other recorder again](#start-the-other-recorder-again).

## 4. Change the configuration

Keep a copy: it is how you undo this step and how you go back later. The command
never overwrites a copy. If one is left from an earlier switch and you have
changed the history-only configuration since, move the old one aside first.

<!-- journey: switch-copy-config -->
```sh
cp -np /etc/tesatlas-hub/config.toml /etc/tesatlas-hub/config.history-only.toml
grep '^mode = "history-only"' /etc/tesatlas-hub/config.history-only.toml
```

**You must see** the line `mode = "history-only"`. Then edit
`/etc/tesatlas-hub/config.toml`:

- remove the `[import_source]` line `mode = "history-only"`, and the table if
  nothing else is in it;
- remove the `[collector.legacy_auth]` table with `enabled = false`;
- set the collector, in place of any `[collector]` table:

  ```toml
  [collector]
  mode = "always_on"
  interval_seconds = 300
  ```

- if you want addresses for the drives and charges that the Hub records, switch
  on [address lookup](../guides/install-debian.md#address-lookup). It sends
  positions to the service that you name.

Leave `bind` and `[tls]` as they are.

<!-- journey: switch-check-config -->
```sh
hub recording-check
```

**You must see** one JSON line whose `reasons` hold none of
`config_unreadable`, `not_always_on` and `collection_disabled`. It still says
`failed`: nothing records yet.

**Undo:**

```sh
cp -p /etc/tesatlas-hub/config.history-only.toml /etc/tesatlas-hub/config.toml
systemctl enable --now tesatlas-hub.service
```

Then [start the other recorder again](#start-the-other-recorder-again).

## 5. Take the login over

Set `TAKEOVER` with the other recorder's own database role, without a password.
Use the one line that fits
([why](../releases/migration.md#command-line-take-over)):

```sh
# PostgreSQL on this machine
TAKEOVER=(--source 'postgresql://<recorder role>@127.0.0.1:5432/<database>')
# Another machine, verified TLS
TAKEOVER=(--source 'postgresql://<recorder role>@<host>:5432/<database>?sslmode=verify-full')
# Another machine on your private network, PostgreSQL with ssl = off
TAKEOVER=(--source 'postgresql://<recorder role>@<host>:5432/<database>' --allow-plaintext-source)
```

The two secrets go through a pipe, never into a file or a command line:

<!-- journey: switch-take-over -->
```sh
IFS= read -r -s -p 'Database password: ' PGPW; echo
IFS= read -r -s -p 'Encryption key: ' KEY; echo
json() { printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g; s/\t/\\t/g'; }
printf '{"postgresPassword":"%s","encryptionKey":"%s"}' "$(json "$PGPW")" "$(json "$KEY")" |
  hub take-over-source-token "${TAKEOVER[@]}" --accept-source-stopped
unset PGPW KEY
```

**You must see** `"status":"taken_over"`, `"firstRefresh":"collector_start"`
and `"refreshProgress":"none_sent"`. Nothing has been sent to Tesla. If you run
it a second time, `"status":"already_taken_over"` with `none_sent` means that the
first run succeeded.

The refusal `drive_routes_waiting` means that imported drives still have no route.
It gives their number, and nothing was written. To fetch them, restore the
history-only file with the command below and do the last part of step 3 again,
from `systemctl start`, then steps 4 and 5. To go on without them, run the
take-over again with `--accept-missing-routes` after `--accept-source-stopped`.
The secrets have to be typed again.

After `source_still_running` or `source_sessions_hidden`, another client may have
written since step 3. Stop it, restore the history-only file and repeat steps 3
to 5:

```sh
cp -p /etc/tesatlas-hub/config.history-only.toml /etc/tesatlas-hub/config.toml
```

For any other refusal, see
[If the take-over cannot finish](../releases/migration.md#if-the-take-over-cannot-finish).

**Undo** (only while the Hub has not been started since), also after a run that
ended with an error or without an answer: sign out with this configuration.

```sh
hub control sign-out
```

**You must see** `"status":"signed_out"` and `"sourceLogin":"not_refreshed"`. No
`sourceLogin` at all means that no login had been stored. Then undo step 4.

## 6. Start the recording Hub

**This is the point of no return for the other recorder's copy of the login.**
The Hub refreshes the login at its first request to Tesla, just after it starts.

<!-- journey: switch-start -->
```sh
systemctl enable --now tesatlas-hub.service
systemctl is-active tesatlas-hub.service
hub status
```

**You must see** `active`, and in `hub status`
`legacyCredentials.refreshProgress` as `completed`. It can show `none_sent` or
`attempt_recorded` for a short time; run it again. `sign_in_required` means that
a new sign-in is needed: see
[Sign in again on a server without a screen](collection-windows.md#sign-in-again-on-a-server-without-a-screen).
On the phone, you must see the same car with the same history.

You can also look for the
[accepted car list line](runbook.md#accepted-car-lists-with-the-legacy-sign-in)
with `login="first"`. It can take a while to appear, and it may be suppressed.

If it still says `none_sent` after two minutes, the Hub may not be running:
`hub status` reads its data, not the service. Look at
`systemctl is-active tesatlas-hub.service` and
`journalctl -u tesatlas-hub.service -n 50`, and clear the cause. To give up
instead, run `systemctl disable --now tesatlas-hub.service` and
`hub control sign-out`. If that answers `"sourceLogin":"not_refreshed"`, the
other recorder's login is still good: undo step 4. Otherwise [go back](#go-back)
from its step 3.

**Keep the other recorder stopped** from now on.

**Undo:** [go back](#go-back).

## 7. Check that it records

<!-- journey: switch-check -->
```sh
hub recording-check
```

**You must see** `"recording":"ok"`. Just after the start it can take a few
minutes. For any other answer, see
[Check that recording has not stopped](runbook.md#check-that-recording-has-not-stopped),
and set up the timer described there.

After the next drive, **you must see** that drive on the phone, under the same
car as the imported history.

After the Hub next renews the sign-in, run the
[car list line check](runbook.md#accepted-car-lists-with-the-legacy-sign-in)
again and look for `login="changed"`. A new sign-in can cause that line too. If
the service has restarted since the renewal, you may see `first` instead.

**Undo:** [go back](#go-back).

## Go back

This returns the Hub to mirroring and the login to the other recorder, after
step 6. Drives and charges that the Hub recorded stay in the Hub. They are not
written into the other recorder's database, and nothing fills the time between
the two recorders.

Park the car first where you can.

1. **Stop the Hub.**

   <!-- journey: go-back-stop -->
   ```sh
   systemctl disable --now tesatlas-hub.service
   ```

   **You must see** `inactive` from `systemctl is-active tesatlas-hub.service`.
   Undo: `systemctl enable --now tesatlas-hub.service`.

   If you enabled the [recording check's timer](runbook.md#run-it-every-five-minutes),
   disable it too, because a mirroring Hub always fails that check.

2. **Sign out while the configuration still says `always_on`.** A history-only
   configuration refuses `sign-out`.

   <!-- journey: go-back-sign-out -->
   ```sh
   hub control sign-out
   ```

   **You must see** `"status":"signed_out"`, with `"sourceLogin":"may_be_spent"`
   if the take-over's login was still in use. Note it: the answer is given once.
   If the command fails, keep the error text, which can be the only place that
   [says what became of the login](../releases/migration.md#going-back-to-a-history-only-hub).
   There is no undo; to record again you take over or sign in again. To keep the
   login in the Hub instead, leave this step out and keep the other recorder
   stopped.

3. **Make the configuration history-only again,** from the copy of step 4. A
   renewed certificate or a new address since then is only in the configuration
   in use, so the commands first take `bind` and the three `[tls]` values over
   from it into the copy. If you added the `[tls]` table after the switch, so
   that the copy has none, add that table to the copy before you run them.

   A history-only Hub listens only on loopback or on one private address, as in
   the guide, so `bind` in the configuration in use must be one of these, not
   `0.0.0.0`. Finish a renewal, or put its copy back, before you go back. The
   commands first keep the copy as it was, in
   `config.history-only.toml.before-go-back`; delete that file once the Hub runs
   history-only.

   <!-- journey: go-back-config -->
   ```sh
   NOW=/etc/tesatlas-hub/config.toml
   OLD=/etc/tesatlas-hub/config.history-only.toml
   [ -e "$OLD.before-go-back" ] || cp -p "$OLD" "$OLD.before-go-back"
   for KEY in bind certificate_path private_key_path public_url; do
     LINE=$(grep -m1 "^$KEY *=" "$NOW") && sed -i "s|^$KEY *=.*|$LINE|" "$OLD"
   done
   cp -p "$OLD" "$NOW"
   ```

   If you have no copy, set everything in
   [History-only settings](../releases/migration.md#history-only-settings). The
   password file of the reader must still be there.

4. **Start the Hub once.**

   <!-- journey: go-back-start -->
   ```sh
   SINCE=$(date '+%Y-%m-%d %H:%M:%S')
   systemctl enable --now tesatlas-hub.service
   systemctl is-active tesatlas-hub.service
   journalctl -u tesatlas-hub.service --since "$SINCE" | grep 'always-on recording handed back'
   ```

   **You must see** `active` and that line. Run the last two commands again until
   you do, but not the first: the line is written once. If it stays away for some
   minutes, do not go on: `journalctl -u tesatlas-hub.service --since "$SINCE"`
   says why, and
   [History-only settings](../releases/migration.md#history-only-settings) lists
   what a start needs. Only a Hub that never got through step 6 has nothing to
   hand back and writes no such line; then `active` is enough. The start closes a
   drive or charge that was still open, at its last sample. On the phone, you must
   see it, with the drives that the Hub recorded and the imported history.

5. **[Start the other recorder again](#start-the-other-recorder-again)** and sign
   in to Tesla in it again.

   **You must see** it record, and after its next drive `hub status` must show
   `historyFreshness.outcome` as `current` and the phone must show that drive.

To switch to the Hub again later, start at step 1.
