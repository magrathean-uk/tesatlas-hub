# Upgrade and rollback

## Recorder 4.6.0 history

**A Hub build reads one recorder release only.** This one reads 4.6.0. Builds made
before 29 December 2026 read 4.5 and refuse 4.6.0. Over a recorder of another release
the Hub goes on serving the history it has, takes in nothing new, and `hub status`
shows `historyFreshness.reason` as `source_schema_unsupported`. So upgrade the recorder
to 4.6.0 before or right after the Hub, restart the Hub, and wait for `current`. After
a rollback such an earlier build still serves its history, but it cannot refresh from a
4.6.0 recorder.

The current Hub admits the reviewed 4.6.0 recorder schema for new reads.
Earlier signed history and legacy tuples remain verifiable. The nullable
`car_settings.usable_kwh_new` value affects the history basis and checkpoint,
but is outside published schema 2.2 rows. One position may serve multiple
drive or charge boundary references. See
[Source schema compatibility](source-schema-compatibility.md) before updating
the recorder again.

Opening the existing store keeps its exports available. After the first
successful standalone 4.6.0 history-only migration with a changed checkpoint,
previously filled tracks for the selected car may be pending. Drive and charge
summaries remain available. Keep the Hub running and the recorder database
reachable through its restricted reader so automatic history refresh and
rebuilds can refill eligible routes in bounded passes. Export the period again
and check `summary.txt` for drives without a `complete` track. See
[Tracks of imported drives](../guides/cli.md#tracks-of-imported-drives) for the
meanings and limitations of the track status.

If a history publication is interrupted, preserve the existing history and
retry the import after the Hub restarts. Keep the previous bundle or package and
its verified backup. For rollback, restore the matching backup with the earlier
build as described below. An earlier build may refuse the 4.6.0 source schema,
so check its supported recorder schema before attempting another import.

## Mac app installations

The native Mac app and its installed service are retired; commit `ab14455d` is
the last one with them. A Hub that the app installed keeps running until you
stop it. [The native Mac app is retired](../guides/install-macos.md) says how to
stop it, back up its data and move to Docker.

## Debian package: upgrade, and going back

Build your own replacement Debian package using [Build from source](../guides/build-from-source.md).
No prebuilt GitHub releases are provided. Retain your previous local package and
its source commit for recovery.

The current `2026.36.2` Debian core package contains core/Legacy collection
only. It omits the command proxy and Fleet Telemetry companions, and it refuses
to upgrade an installation that still has them (see
[below](#installations-with-the-retired-command-proxy-or-fleet-telemetry-services)).
Do not replace an existing Fleet deployment with a core-only package without
separately verified compatible companions.

The commands below run as `root` in the shell you used for the
[install guide](../guides/install-debian.md#choose-the-settings) (its `hub` function is
defined there; a minimal Debian has no `sudo`).

### Upgrade

Back up first, with the Hub stopped. The recovery password is at least 12
characters; type it when asked, or set `BACKUP_PASSWORD` beforehand:

<!-- journey: backup -->
```sh
systemctl stop tesatlas-hub.service
install -d -o tesatlas -g tesatlas -m 0700 /srv/tesatlas-hub-backups
[ -n "${BACKUP_PASSWORD:-}" ] || read -r -s -p 'Recovery password: ' BACKUP_PASSWORD; echo
printf '%s\n' "$BACKUP_PASSWORD" | hub backup --destination /srv/tesatlas-hub-backups
BACKUP_FILE=$(ls -t /srv/tesatlas-hub-backups/*.tlbk | head -n 1)
printf '%s\n' "$BACKUP_PASSWORD" | hub verify-backup --source "$BACKUP_FILE"
```

Keep `$BACKUP_FILE`, the password and the old package. A backup holds the history
and the catalogue, not the configuration, the TLS identity, the saved source
password file or paired phones (see [Backup and recovery](../operations/backup-and-recovery.md)).
Put the new package in a folder of its own, so that the pattern below matches only
that file, then install it over the old one and check it:

<!-- journey: upgrade -->
```sh
apt install ./tesatlas-hub_*_"$(dpkg --print-architecture)".deb
systemctl start tesatlas-hub.service
hub status
```

The package keeps your configuration, data of schema 78 or later is migrated
forward by the new build, and the service restarts if it was running. Older data
is refused before anything changes, and the previous build is put back (see
[Data from before schema 78](#data-from-before-schema-78)). Every build has its own
Debian version (`2026.36.2-1+build<count>.<commit as letters>`, see
[packaging/README.md](../../packaging/README.md)), so a later build is a
normal upgrade and `--reinstall` is only for putting back the very same build.

If the new build refuses the configuration, or does not serve and the data did
not need a migration, the package puts the previous build back and says why.
Correct the cause, then install the package file again, with `dpkg` this time:

<!-- journey: upgrade-again -->
```sh
dpkg -i ./tesatlas-hub_*_"$(dpkg --print-architecture)".deb
```

`apt install` and `dpkg --configure` refuse here, because the program in place is the
previous one, and `apt install --reinstall` stops with `No file name for
tesatlas-hub`. After a migration the previous
build cannot read the data, so the new one stays, stopped. Clear the cause the
message names and run `dpkg --configure tesatlas-hub`, which also starts the Hub
again if it was running. An upgrade that was cut off during its migration is
finished in the same way, or by installing a newer package file; until then
`status` says that the upgrade is unfinished. If the disk is too full for the
last step, which only makes the database file smaller, the Hub starts without it
and tries again at each start. A sign-in that has ended is only a warning: the Hub
keeps serving its history. A history pack that is missing or damaged is a
warning too: the Hub runs and serves the rest. Run `doctor`, then import again
or restore a backup.

A history-only Hub keeps its stored history basis across an upgrade unless the
new build changes the history projection revision (its release notes say so).
With the same revision and no new source data, the first refresh finds the
history current: nothing is rebuilt and the Apps download nothing new. A new
revision, or the first upgrade from a build that recorded its version and commit
in the basis instead, makes that refresh report `basis_changed` and rebuild the
history in the background at once, without waiting for
`full_rebuild_interval_minutes`; until it finishes `status` shows the earlier
history, with the rebuild's progress.

This build changes the history projection revision from 8 to 9, so a stored
basis from revision 8 is rebuilt once. The recorder remains the authoritative
history. Keep it configured and reachable, keep your Hub backup and allow
substantial disk space. A full rebuild replaces changed positions outside
drives in the Hub's local copy. It also retires copies that the recorder has
deleted or moved into a drive. Periods the Hub recorded itself are kept.
With `full_rebuild = false`, run the history import yourself. Stopping the Hub
cleanly during a background rebuild makes it run again at the next start.
A failed rebuild waits before another attempt. See
[Background full rebuild](../guides/configuration.md#background-full-rebuild).

### The recording check's timer

The package includes `tesatlas-recording-check.service` and
`tesatlas-recording-check.timer`. An upgrade neither enables the timer nor
creates or changes `/etc/tesatlas-hub/recording-check-monitor.conf`. Units that
you wrote by hand under these names in `/etc/systemd/system` take precedence and
go on unchanged. To set up the packaged timer, or to change over to it, see the
[runbook](../operations/runbook.md#run-it-every-five-minutes).

With scheduled backups on, `recording-check` can now exit with 1 because of a
backup, even while recording and delivery are fine. This also applies to a
hand-written timer or a monitoring agent. Restart the Hub after setting a
schedule. See [Scheduled backups](../operations/runbook.md#scheduled-backups).

### Data from before schema 78

This build reads schemas 78 to 85. `verify-backup` and `restore-data` accept
backups of the same range and refuse any other, naming the backup's schema (see
[Which backups this build restores](../operations/backup-and-recovery.md#which-backups-this-build-restores)).
Every tagged version holds older data:
`v1.0.0-alpha.1` schema 49, `v1.0.0-beta.1` schema 56, `v1.0.0` and `v2026.36.1`
schema 57. If the recorder still has the history,
[import it](../guides/install-debian.md#import-the-first-history) into a new Hub:
that is the simple and tested way.

To carry the old data over instead, build the source commit
`01f9490aef0c5fcb53095d39db74c24ee9e42417` in a separate checkout as a stepping
stone. It is the last commit that migrates every older schema, and it stops at
schema 78; no tagged release does this. Its program still has the package's
earlier name.

1. Stop the old Hub and copy its data folder. Work only on the copy, and keep
   the original with the build that wrote it.
2. Run `init` of the stepping stone build with a configuration whose `data_dir`
   is the copy.
3. Run `init` of the present build with a configuration whose `data_dir` is the
   same copy, then `status`. Check the car, the latest drive and the latest
   charge before you put the copy in place of the new Hub's data.

The third step accepts only history that came from an import. Data with drives
or charges that an older Hub collected itself is refused with
`schema v80 refuses this store`, and the copy stays at schema 78. Keep the
original and the build that wrote it to read that history.

### Moving from the package's earlier name

Source builds made before 16 November 2026 were called `teslatlas-hub`, with
the service `teslatlas-hub.service` and the data in `/var/lib/teslatlas-hub`.
The present package is separate from it: it starts empty beside the old one, on
the same default address, and prints a warning when it finds the old folder.
Nothing is moved or deleted for you. A Compose installation of that time kept
its data in the volume `teslatlas-hub-data`; see
[Data from the project's earlier name](../guides/install-docker.md#data-from-the-projects-earlier-name).

The present build reads data of schema 78 or later. Older data, including that
of the tagged `2026.36.1`, cannot be moved as it is: leave it and
[import from the recorder](../guides/install-debian.md#import-the-first-history)
into the new Hub, or see [Data from before schema 78](#data-from-before-schema-78).

To move newer data, install the present package, set up its configuration as in
the [install guide](../guides/install-debian.md), and copy the data while both
services are stopped. Never run both with one vehicle sign-in.

```sh
systemctl disable --now teslatlas-hub.service
systemctl stop tesatlas-hub.service
mv /var/lib/tesatlas-hub /var/lib/tesatlas-hub.empty
cp -a /var/lib/teslatlas-hub /var/lib/tesatlas-hub
chown -Rh tesatlas:tesatlas /var/lib/tesatlas-hub
hub preflight
```

The output of `preflight` names the stored schema (`stored=` or
`storedSchemaVersion`). If it is 78 or later, run
`systemctl start tesatlas-hub.service`, which migrates the copy, and check
`hub status`. If the Hub refreshes from a recorder, its password file must exist
at the path the import used. Keep the old folder until the car, the latest drive
and the latest charge are right.

### A configuration with the earlier name of the import table

Earlier builds read the import settings from `[import_source]` and, with a
warning, from a table named after the recorder. The earlier table name is now
refused, so the package puts the previous build back. Before installing, rename
the table in `config.toml` to `[import_source]`, and its sub-table to
`[import_source.current]`. The keys and values stay as they are. A script that
calls the earlier name of `source-check` needs the new name as well.

### A loopback history-only configuration with TLS

A history-only configuration that binds loopback and has a `[tls]` table now
needs its `public_url` to be `https://` at exactly the bind address and port.
A hostname there (a TLS-passthrough proxy or tunnel name) makes the Hub refuse
to load the configuration, so the package puts the previous build back.
Change `public_url` to the bind address, or remove `[tls]` to serve loopback
over plain HTTP, before installing. The shipped Linux configuration binds
`127.0.0.1:8080` without TLS and is not affected.

### Before going back to a build without the background rebuild

A build from before the background full rebuild refuses to start when
`config.toml` sets `full_rebuild`, `full_rebuild_interval_minutes` or
`full_rebuild_parallel_copy_lanes` in `[import_source]`. Remove those keys
(see [Background full rebuild](../guides/configuration.md#background-full-rebuild))
before installing the earlier build.

### Going back while a paused fall waits

Going back to an earlier package while a low energy reading of a paused charge is
still waiting for the next one can leave the energy of that one charge unknown.

### Installations with the retired command proxy or Fleet Telemetry services

No prebuilt package ever shipped these two services; only a local source build
could have added them. The package does not migrate or restore them. If
`tesatlas-command-proxy.service`, `tesatlas-fleet-telemetry.service`, their
programs under `/usr/lib/tesatlas-hub/`, their enablement links under
`/etc/systemd/system` or their two configuration files
(`/etc/tesatlas-hub/command-proxy.env`, `/etc/tesatlas-hub/fleet-telemetry.json`)
are present, `apt install` stops before it unpacks anything. The old
installation keeps running unchanged, and the message lists what it found with
the exact commands to run as `root`:

- create a private directory (`/root/tesatlas-hub-retired-sidecars`) and copy
  the old configuration files into it with `cp -p`, which keeps their modes;
- stop and disable each service;
- remove the unit files, enablement links, programs and configuration files it
  names, then `systemctl daemon-reload` and `systemctl reset-failed` for each
  service (an error that a unit does not exist can be ignored).

Run them, then repeat the `apt install` above. The Hub's own service, data and
configuration are not part of those commands. The Hub does not read the kept
copies; delete them when you no longer need the old settings. Keys, certificates
and tokens the two services created (for example `tls.key` or
`fleet-telemetry-bearer`) are not in that list and stay where they are: delete
them yourself once nothing needs them.

### Installing an older package over newer data

The current Debian maintainer scripts preserve the contents of the installed
`config.toml`. They still set its owner and permissions. In this build and
the tagged 1.0.0 and 2026.36.1 builds, geocoding and terrain lookups default
to off when omitted. Keep a private copy of the file before changing
versions. An older package may rewrite settings during configuration.

Calendar versions make no downgrade promise. Once a newer build has migrated
the data, an older package cannot read it. Installing one anyway is refused and
leaves the data untouched. This build and later ones say so in these words, and
name the few other things that did change (an older build printed only
`unsupported hub schema version N`, and the same advice applies):

```text
TESATLAS_DATA_NEWER_THAN_BUILD: the Hub data in /var/lib/tesatlas-hub is newer than this package can read.
  tesatlas-hub: unsupported hub schema version 85: the data is newer than this build ...
  The data itself was not changed, and the service is left stopped.
  What did change: /etc/tesatlas-hub/config.toml ownership and mode were set to root:tesatlas and 0640,
  the owner and mode of /var/lib/tesatlas-hub were set to tesatlas and 0700, and the files kept to roll back
  to the older build were removed.
```

The package is left unconfigured, the data is untouched, and the service stays
stopped (the changes above affect permissions and rollback files). If it was
running before, the next package that configures successfully starts it again. If you start it anyway it does not restart forever: after five
starts in five minutes the unit ends `failed` and the journal shows the same
refusal. Either install the newer package again, or
go back to the older build with the backup you made before upgrading. The
older build restores that backup itself. `restore-data` first opens the configured
data folder, which an older build cannot read, so the newer data is moved aside
before the restore. The empty folder created for the command holds only lock
files, and is replaced by the restored data:

<!-- journey: downgrade -->
```sh
systemctl stop tesatlas-hub.service
mv /var/lib/tesatlas-hub /var/lib/tesatlas-hub.newer
install -d -o tesatlas -g tesatlas -m 0700 /var/lib/tesatlas-hub /srv/tesatlas-hub-restore
printf '%s\n' "$BACKUP_PASSWORD" | hub restore-data --source "$BACKUP_FILE" \
  --destination /srv/tesatlas-hub-restore/data
rm -rf /var/lib/tesatlas-hub
mv /srv/tesatlas-hub-restore/data /var/lib/tesatlas-hub
rmdir /srv/tesatlas-hub-restore
[ ! -d /var/lib/tesatlas-hub.newer/tls ] || cp -a /var/lib/tesatlas-hub.newer/tls /var/lib/tesatlas-hub/
dpkg --configure tesatlas-hub
systemctl reset-failed tesatlas-hub.service
systemctl start tesatlas-hub.service
hub status
```

The `cp` line keeps the certificate that `lan-tls` made for your phones. A backup
does not hold it, and without it a Hub that listens on your network does not start.

Check the car, the latest drive and the latest charge. Keep
`/var/lib/tesatlas-hub.newer` until you are sure; installing the newer package
again over the restored data migrates it forward once more. `restore-data` needs
the Hub's home folder, `/var/lib/tesatlas-hub`, to exist and be owned by
`tesatlas`; without it the command stops with `home_missing` and names the
folder. The restored data has no pairing, so every phone pairs again, and its
saved source needs the password file at the same path.

### Resuming an interrupted history download

An older Hub may have signed two lists of packs for the same snapshot and
kept the phone's last selection only in memory. After a restart, upgrade or
rollback, a bundle request for that snapshot can return an empty HTTP 404.
Keep the verified chunks. Fetch the remaining objects by digest from the
signed manifest or request a fresh manifest. Check the signature, length
and digest before using each object. A response with no remaining bytes
completes the download only if every listed chunk has already been verified.

Readers that understand the roots-first layout select `hub-sync-v1@1.9.0`.
A 1.8 reader may receive HTTP 406 when the Hub cannot offer a compatible
layout. Use the supported head-bound bootstrap in that case. The
[Protocol guide](../../protocol/README.md) describes the selectors.

### Going back to an earlier build of the same schema

Every build has its own Debian version (see
[packaging/README.md](../../packaging/README.md)), so going back to
an earlier build that uses the same data schema is a real downgrade. This is
safe only to a build that reads the history refresh row the newer build writes
(see the next section). The first such build is the one made from source commit
`81431078` (`fix(history): read unknown stored refresh outcomes and reasons as
unknown`) or any later one; `tesatlas-hub source` on the earlier package names
its commit, and `git merge-base --is-ancestor 81431078 <that commit>` succeeds
for a build that qualifies. To go back to one of those, keep the earlier package,
stop nothing by hand, and run:

```sh
apt install --allow-downgrades ./tesatlas-hub_<earlier Debian version>_"$(dpkg --print-architecture)".deb
```

(`dpkg -i` does the same.) `scripts/build-deb.sh --output-dir` names each package
after its full Debian version. For a file with another name,
`dpkg-deb --field FILE.deb Version` prints the version.

The data folder is kept. The earlier build reads the data the later one wrote,
including the stored refresh row, as long as the schema is the same. If the
schema differs, the install is refused as described above and the data is
untouched. To go back to a build older than `81431078`, do not install it over the
newer data: restore the backup you made before upgrading, as in the next section.

### Going back to a build older than commit 81431078 at the same schema

Builds made before commit `81431078` (including every build from before the
Linux core) share schema 85 with this one, so nothing stops the package install,
but they cannot read the history refresh row that
this build writes when a refresh needs attention (it now carries a `reason`).
On such a build `hub status` can fail with an import generation conflict
until its first refresh replaces the row, and a package health check that runs
`status` can fail with it, so an in-place downgrade can fail its own health
check. This build and later ones ignore fields they do not
know in that row and read an outcome or reason value they do not know as
`unknown` in `status`, so neither a new field nor a new reason value makes the
row unreadable. A change to the shape of an existing field is not covered. To go back,
restore the backup you made before upgrading, as above, instead of installing
the older package over the newer data. A backup taken by this build holds the
same row and fails in the same way.

## Docker

For a Compose installation, follow
[Back up, upgrade and go back](../guides/install-docker.md#back-up-upgrade-and-go-back):
it keeps the old image, backs up to a host folder and restores into a new volume.

## Prepare

1. Record the installed version, platform, configuration location, and current
   service status. Save the previous Debian package.
2. While the existing Hub service is running, close the collection window and
   wait for `window status` to report `closed` (always-on collection has no
   window and skips this), and export recovery credentials
   using [Backup and recovery](../operations/backup-and-recovery.md). Export is
   forwarded to the service and refuses to run while it is stopped.
3. Stop Hub (`systemctl stop tesatlas-hub.service` on Debian), then create,
   verify and retain an offline data backup. The
   backup takes the exclusive Hub instance lock. Keep the data backup,
   credential export and recovery key private and separately recoverable.
   Prevent simultaneous collectors from owning the same refresh credentials.
   A data-only restore does not restore collector authority, TLS,
   configuration or service state; retain and rehearse those inputs separately.
4. Inspect your new Debian package and retain its checksum, source commit, toolchain
   versions and completed build/test results.

## Install and check

Install the Debian package following the
[Debian](../guides/install-debian.md) guide. Preserve existing data and
configuration. For the current Debian candidate, confirm the installed binary
reports `tesatlas-hub 2026.36.2`; use the version matching the selected package
on other platforms. Run `doctor` and `status` against the existing
configuration, and inspect logs.
Start collection only after configuration and diagnostics are usable. On Debian
inspect the systemd unit.
These local checks do not by themselves prove fresh vehicle data or recovery.

## Recover from a failed upgrade

Stop the failed service and preserve its diagnostics privately. Calendar
versions make no database, API, or sync compatibility promise. Never start an
older binary against a data directory already migrated by a newer version.
Verify the previous backup, restore it into a new private directory, restore
its separately exported recovery credentials when applicable, then select that
restored directory while the service remains stopped before installing the
matching previous Debian package. The exact synthetic Debian ARM64
`2026.36.1-1 -> 2026.36.2-1` journey was rolled back this way with an earlier
build of `2026.36.2`; the present build no longer migrates the data of
`2026.36.1`, and this is not a general cross-version downgrade promise. Never let old and new instances
refresh the same credentials concurrently.
