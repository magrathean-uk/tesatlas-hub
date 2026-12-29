# The native Mac app is retired

Tesatlas Hub no longer has a native Mac app or an installed Mac service. Commit
`ab14455d` is the last one with them; `git show
ab14455d:docs/guides/install-macos.md` shows this page as it was then.

- To run a Hub on a Mac, use [Docker Compose](install-docker.md). Docker Desktop
  has not been tested: read [What is proven](install-docker.md#what-is-proven)
  and [Requirements](install-docker.md#requirements) first. A Mac has no
  `/etc/machine-id`, so set `TESATLAS_HUB_MACHINE_ID_FILE` as the requirements
  describe.
- A source checkout still builds on a Mac for development; see
  [Build from source](build-from-source.md). Without `--config`, a Hub run from
  source reads `~/Library/Application Support/Tesatlas Hub/config.toml`, the
  configuration of a native installation, so give a development run its own
  configuration and data folder.

## Move on from a native installation

A Hub that the app installed keeps running until you stop it. It leaves these on
the Mac:

- **Tesatlas Hub.app** in `/Applications` or `~/Applications`, which holds the
  Hub program that the service runs, except that an older per-user agent may
  run a program outside the app;
- the per-user LaunchAgent `com.tesatlas.hub`, in
  `~/Library/LaunchAgents/com.tesatlas.hub.plist`, which launchd loads at login;
- the data folder `~/Library/Application Support/Tesatlas Hub`, with
  `config.toml` and `data`;
- the logs in `~/Library/Logs/Tesatlas Hub`; and
- if the app saved a backup recovery password, a login keychain item with the
  service name `uk.magrathean.tesatlas.hub.backup`.

An installation from before the project's rename uses the earlier spelling in
these names.

Run the commands below as the signed-in user, in one Terminal window. Set `hub`
to the program inside the app (under `~/Applications` if it is installed there):

```sh
hub="/Applications/Tesatlas Hub.app/Contents/Resources/tesatlas-hub"
```

### Stop the job

If the Hub records, close its collection window and repeat the second command
until it reports `closed`:

```sh
"$hub" window close
"$hub" window status
```

Quit the app, then stop the job:

```sh
launchctl disable gui/$(id -u)/com.tesatlas.hub
launchctl bootout gui/$(id -u)/com.tesatlas.hub
```

`disable` keeps launchd from loading the job again at the next login, and
`bootout` stops it now. If `bootout` reports that the job is already absent,
continue. Do not press **Start Hub** in the app afterwards: that enables the job
again.

### Back up the data

Back up before you move or remove anything. The command needs the Hub stopped.
It asks for a recovery password of at least 12 characters; keep it, because no
backup opens without it. Replace `<file>.tlbk` with the name of the file that
`backup` writes:

```sh
mkdir -m 700 "$HOME/tesatlas-hub-backup"
"$hub" backup --destination "$HOME/tesatlas-hub-backup"
"$hub" verify-backup --source "$HOME/tesatlas-hub-backup/<file>.tlbk"
```

A data backup holds the history and the catalogue, not the vehicle sign-in or
the pairings. Keep a copy of `config.toml` as well.

### Move to Docker

Two services must never share a login: a refresh token works once, and a second
service that sends it can end the sign-in. Keep the Mac job disabled before a
Docker Hub signs in with the same account.

- A history-only Hub can import again from the recorder; see
  [History-only Hub for a recorder](install-docker.md#history-only-hub-for-a-recorder).
- A Hub that recorded used collection windows. In a container it records with
  `mode = "always_on"` and a positive `interval_seconds` under `[collector]`,
  because a Linux Hub cannot confirm a first window issuer; see
  [Always-on collection](../operations/collection-windows.md#always-on-collection-linux).
  Its backup carries its history; see
  [Restore into a new volume](install-docker.md#restore-into-a-new-volume).
  Sign the Docker Hub in to the vehicle account again. That restore sequence has
  not yet been run in a container.

Pair every phone again. Keep the Mac data folder and the backup until the new Hub
shows the history you expect.

### Remove the old installation

When the new Hub is right, remove the agent:

```sh
launchctl enable gui/$(id -u)/com.tesatlas.hub
rm "$HOME/Library/LaunchAgents/com.tesatlas.hub.plist"
```

Then move the app to the Trash. After checking them for backups, exports, links
and mount points, you can remove the data folder and the log folder. Keychain
Access removes the keychain item.

### Installer-era administrator cleanup

An installation made with the old package installer also has files that root
owns. After every local user has removed their agent, an administrator can
remove `/Library/Application Support/Tesatlas Hub` and the old
`/private/var/tmp/com.tesatlas.hub-upgrade-<uid>` directory for each identified
user. Check each exact target before removal; the per-user Hub data under
`~/Library` is separate. Forget the two old receipts with
`sudo pkgutil --forget com.tesatlas.hub.service` and
`sudo pkgutil --forget com.tesatlas.hub.app`.
