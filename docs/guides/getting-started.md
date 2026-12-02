# Get started with Tesatlas Hub on Mac

Your existing recorder keeps collecting. Tesatlas Hub stores a read-only
history copy for one selected car on your Mac.

## Before you download

- Keep your existing recorder running on its usual host.
- Use a recorder with the [supported database schema](../releases/source-schema-compatibility.md#current-contract-schema-20261102130000).
  Hub checks the schema at connection time.
- Use an Apple-silicon Mac. The app targets macOS 13 or later and the
  unsigned release candidate was tested on macOS 27.2 with PostgreSQL 18.7.
  Check the release page for versions verified with the signed download.
- [Prepare the PostgreSQL reader](#prepare-the-postgresql-reader). Have the
  database URL, car ID and protected password file ready before installing.

## Prepare the PostgreSQL reader

Connect to your recorder's **history database** as its administrator in
`psql`. In this example the database is called `vehicle_history`. Replace
that name if yours differs.
Use a new password when prompted and keep it in your local password manager.

```sql
CREATE ROLE tesatlas_reader LOGIN;
\password tesatlas_reader
GRANT CONNECT ON DATABASE vehicle_history TO tesatlas_reader;
GRANT USAGE ON SCHEMA public TO tesatlas_reader;
GRANT SELECT ON
    public.schema_migrations, public.settings, public.car_settings, public.cars,
    public.addresses, public.geofences, public.states, public.drives, public.positions,
    public.charging_processes, public.charges, public.updates
TO tesatlas_reader;
```

Keep this role out of other roles. It needs no privileges on private schemas
or write privileges, including any inherited through `PUBLIC`. Ask the database
administrator to check those grants if Hub refuses the role. To find the
numeric car IDs in this database, run
`SELECT id FROM public.cars ORDER BY id;`. Choose the one for the car whose
history you want on this Mac.

Use the URL `postgresql://tesatlas_reader@db.example.net:5432/vehicle_history` with
your actual database host, port and name. Keep the remote PostgreSQL endpoint
on your private network. Its TLS certificate must match the host in the URL and
chain to a certificate trusted by macOS. For PostgreSQL on the same Mac, use
`127.0.0.1`. The URL has no password or connection options.

On the Mac, run the following in Terminal and enter the same reader password
at the hidden prompt. The command creates a new owner-only file in your home
folder and refuses to overwrite an existing file.

```sh
(
    printf 'PostgreSQL reader password: '
    IFS= read -r -s reader_password || exit 1
    printf '\n'
    [ -n "$reader_password" ] || exit 1
    umask 077
    set -C
    printf '%s\n' "$reader_password" > "$HOME/.tesatlas-source-password"
)
```

## Install and open the first history

1. Use the signed, notarised Tesatlas Hub download from the Magrathean product
   site when the Mac release is available. The bundle identifier is
   `eu.tesatlas.hub.app`. Check the version and checksum published with the
   download. Copy the app to Applications and open it normally.
2. On **Connect history**, enter the PostgreSQL URL and car ID. Choose the
   password file. In the file chooser, press Shift-Command-G and enter
   `~/.tesatlas-source-password` if you used the Terminal command. Allow
   the schema check and click **Connect**. If the source is unreachable,
   check its address and reachability, then click **Retry**.
3. Choose **Import History**. Check the selected car and displayed summary
   after the import completes. Click **Continue**, then **Start Hub**.
4. Compare **Latest completed drive** and **Latest completed charge** on the
   dashboard with records for the same car in your recorder. An open drive or
   charge stays open until the source records its completion.

## When the Mac or source goes offline

Your recorder continues while the Mac sleeps, shuts down or closes the app
window.
The local Hub updates on start, wake and its 30-minute refresh interval.
If the source is unavailable, the previous history stays readable. Check the
last source observation and the last successful import on the dashboard.
Hub retries once after one minute, then waits for the next wake or restart.
After restoring source access, you can restart Hub from the app.

### Refresh a large history manually

Automatic refresh is limited to 250,000 total database rows for the selected
car. A source can exceed this limit even when only a few rows changed. Hub
keeps the previous history available. Use a manual history import to update
the local copy.

1. Wait for any import or backup to finish, then choose **Stop Hub** in the
   Mac app. Leave your existing recorder running.
2. In Terminal, use the same password-free database URL, car ID and reader
   password file as during setup. Change the app path if you installed it
   outside Applications.

   ```sh
   hub="/Applications/Tesatlas Hub.app/Contents/Resources/tesatlas-hub"
   config="$HOME/Library/Application Support/Tesatlas Hub/config.toml"
   "$hub" --config "$config" migrate \
       --source 'postgresql://tesatlas_reader@db.example.net:5432/vehicle_history' \
       --car-id 101 \
       --postgres-password-file "$HOME/.tesatlas-source-password" \
       --online-snapshot --history-only --accept-schema-evidence
   ```

3. Choose **Start Hub** after the command finishes. If the import succeeds,
   check the last successful import and compare the latest completed drive
   and charge with your recorder. If it fails, start Hub to view the last
   successful history and use the command's error to troubleshoot.

## Pair your client

The release page lists the client combinations verified with the Mac download.

## Keep a recovery copy

Keep an [encrypted recovery copy](../operations/backup-and-recovery.md#mac-history-recovery).
Before replacing a bundle, read [Upgrade and rollback](../releases/upgrade.md).
