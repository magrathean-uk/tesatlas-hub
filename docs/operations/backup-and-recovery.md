# Backup and recovery

Hub separates ordinary data backup from credential disaster recovery.

## Mac history recovery

Use the Mac app's backup settings to create and verify an encrypted
generation. Keep the recovery password and the original generation available.
A history-only installation has no vehicle account credentials to export.
Your existing recorder continues while the Hub is stopped.

Restore to a new private directory to check a backup before you rely on it.
Leave the working Hub data folder in place. Stop the Hub from its Mac app
before an offline backup or restore. Set `hub` to the executable inside the
signed bundle that matches the backup, and set `backup_file` to your encrypted
generation:

```sh
hub="/Applications/Tesatlas Hub.app/Contents/Resources/tesatlas-hub"
backup_file="/path/to/your-generation.tlbk"
recovery_dir=$(mktemp -d "$HOME/Tesatlas-Hub-Recovery.XXXXXX") &&
    "$hub" verify-backup --source "$backup_file" &&
    "$hub" restore-data --source "$backup_file" --destination "$recovery_dir/data"
```

Both commands prompt for the recovery password. Confirm that their
`generation`, `installationId` and `memberCount` values agree. For an offline
history check, save the following as `config.toml` in the new private recovery
folder. Set `data_dir` to the absolute path of its restored `data` folder.

```toml
data_dir = "/absolute/path/to/the/recovery/folder/data"
bind = "127.0.0.1:8787"

[collector.legacy_auth]
enabled = false

[import_source]
mode = "history-only"
```

Run `"$hub" --config "$recovery_dir/config.toml" status` in the same Terminal
session. The command opens the restored copy read-only for offline inspection.
Compare the car in `vehicles` and the completed drive and charge timestamps in
`historyFreshness` with the records covered by the backup. Keep the original
generation and the working Hub folder until you have verified the copy.

## Create and verify a data backup

The following commands are for a Debian package installation. Create a private
destination folder owned by the service account; each `backup` run adds one
encrypted file, `teslatlas-hub-backup-<time>-<generation>.tlbk`, to it. On a
volume that enforces ownership, `backup` refuses a folder that other accounts
can read, list or enter (any group or other mode bit, or an access control
list entry that allows anything; use mode 0700), and it refuses a destination
that is a symbolic link: name the folder itself. The checks apply to the folder
actually opened, so renaming a parent folder during the run cannot redirect it.
Scheduled backups and `backup-now` keep their own rule: no other account may
write to the folder.

A catalogue above about 192 MiB also needs scratch space, by default in the
data directory on Linux; see
[Scratch space for a large catalogue](#scratch-space-for-a-large-catalogue).

Offline backup takes the exclusive Hub instance lock and refuses to run while
Serve owns it. Stop Hub before `backup` or `backup-plaintext-directory`.
While Hub runs, `backup-now` makes the same encrypted backup through the service.
A scheduled or manual encrypted backup waits up to ten seconds for a
publication in progress before taking its snapshot. The wait holds no
writer lock. If the publication gate stays busy, the job fails before
publishing anything. Check the previous backup and retry once publication
has finished.

On Debian the packaged service uses `ProtectSystem=strict`. Both scheduled
backups and `backup-now` need a destination writable inside that service.
An offline backup runs outside those mount restrictions. For a separate
destination, create the private directory first. Use `systemctl edit
tesatlas-hub.service` to add just that directory, as in this example.

```ini
[Service]
ReadWritePaths=/srv/tesatlas-hub-backups
```

Keep the existing data directory permission and `ProtectSystem` setting.
The running process needs a restart for the new mount permissions to take
effect. Apply the change before first start or at a planned recording
handover. Confirm the destination is mounted, make a test backup with a
fresh request ID and verify its archive before depending on the schedule.

A slow backup can outlast the 180-second command timeout. A missing reply
leaves the outcome uncertain. Keep the service running. Use the request
ID from the error with `backup-result --request-id <uuid>`. You can also
pass a fresh UUID to `backup-now --request-id <uuid>` before starting
to make the result identifiable if the terminal closes. Keep the same
configuration and service account for both commands.

- `running` means the service is still processing the original request.
- `completed` includes the complete backup report. Check the generation
  and verify the backup before relying on it.
- `failed` includes the original refusal code and message.
- `unconfirmed` means a worker stopped without returning a result.

The service keeps running requests and the latest 128 finished requests
in memory. A lookup never starts a backup. Reusing a retained ID is
refused. After a service restart, expiry or a request that never arrived,
`backup_result_unknown` cannot tell you whether a backup was made. Check
and verify the destination before starting another run with a fresh ID.

Credential export and restore are forwarded to the running service and require
a closed collection window. To retain both recovery artefacts, first
[export recovery credentials](#export-recovery-credentials) while Hub is running,
then stop Hub for the offline data backup. Keep the service running for
`export-recovery-credentials` and `restore-recovery-credentials`.

Backups are encrypted by default with a recovery password you keep (at least
12 characters, at most 1 KiB). Only the length is checked. Whoever copies an
archive can try passwords on it at leisure, so use a generated one:
`tesatlas-hub generate-backup-password` prints a new random password and saves
it nowhere. A long password from a password manager is as good. Keep it outside
this computer: without it no backup opens.

The password is never a command argument or an
environment variable. On a terminal, `backup` asks for it twice with echo off,
and `verify-backup` and `restore-data` ask once. Delete or Backspace, Ctrl-W
and Ctrl-U edit the line; Ctrl-C (also Ctrl-\, Ctrl-Z, Ctrl-Y or Ctrl-D)
cancels the prompt. A line longer than 1 KiB is refused whole, never shortened.
The terminal settings are restored when the prompt ends, is cancelled or the
command is stopped by SIGINT, SIGTERM, SIGHUP or SIGQUIT; if they cannot be
restored the command says so, and `stty sane` restores them.

Ctrl-C or SIGTERM during `backup` or an encrypted `restore-data` cancels the
run. The command removes its working copy, its unfinished file and its
decrypted staging, then ends with `the backup or restore was cancelled`. This
can take a moment, so wait for it. A second signal is ignored for ten seconds
and then ends the command at once. `kill -9`, a power loss or a second signal
after that time can leave these files behind;
[Scratch space](#scratch-space-for-a-large-catalogue) and [Restore](#restore)
say where they are.

When standard input is not a terminal, the commands read the password from it
instead, for example from a protected password file:

```sh
systemctl stop tesatlas-hub.service
install -d -o tesatlas -g tesatlas -m 0700 /srv/tesatlas-hub-backups
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml backup \
  --destination /srv/tesatlas-hub-backups
runuser -u tesatlas -- /usr/bin/tesatlas-hub verify-backup \
  --source /srv/tesatlas-hub-backups/teslatlas-hub-backup-<time>-<generation>.tlbk
```

(The commands run as `root`; a minimal Debian has no `sudo`. The same sequence,
with the password handled for you, is in
[Upgrade and rollback](../releases/upgrade.md#debian-package-upgrade-and-going-back).)

Standard input is read in one of two modes:

- One line (the default): the first line is the password. It ends at the first
  line end (a CR before it is dropped) or at the end of the input, and the
  command continues as soon as that line end arrives, even if the sender keeps
  the pipe open. Input that arrives together with the line, after its end, is
  refused rather than ignored. An empty line, or a CR or NUL inside the line,
  is refused.
- A password file: when the first line is exactly `#pw-file`, everything after
  it up to the end of the input is read as the content of a backup password
  file, by the rule scheduled backups apply to their `password_file`: at most
  1 KiB, one trailing line end ignored, and any line ends or NUL inside kept.
  Use this mode for a password that scheduled backups accepted but one line
  cannot carry. The command waits for the end of the input, so close it after
  the file:

```sh
{ printf '#pw-file\n'; runuser -u tesatlas -- cat /etc/tesatlas-hub/backup-password; } | \
  runuser -u tesatlas -- /usr/bin/tesatlas-hub verify-backup \
  --source /srv/tesatlas-hub-backups/teslatlas-hub-backup-<time>-<generation>.tlbk
```

`verify-backup` authenticates and reads the whole bundle without writing
anything. A wrong password is refused.

Before it writes anything, `backup` checks that the destination can hold the
whole bundle, including each file's record and the encryption overhead, and
that the Hub's data folder can hold the run's short-lived pack records. If the
volume still fills during the run (another program took the space), the run
fails with an error and leaves the earlier generations and the Hub's data as
they were. On a volume that enforces ownership it also removes its unfinished
file. On a network share or a volume that ignores ownership the Hub removes
nothing. There a failed run empties its own incomplete file where it still can,
and the file stays under a name such as
`.teslatlas-hub-backup-<generation>.partial`. A run that was killed, or that
stopped with its archive complete but not yet published, leaves the file at
its full size. The failure message of a backup, by the service or by the
`backup` command, and the `rotationError` of the next successful report name
these files. Delete them by hand while no backup runs. A run
reports success only after it has read the published file back in full: on a
volume that enforces ownership it must be the same file the run wrote,
unchanged; on a network share or a volume that ignores ownership the file under
the final name is read again after that and must match, byte for byte, what
the run wrote. Otherwise the run fails with `invalid_publication`. Stopping a
run (for example with the service) also stops that read-back, and a stopped run
removes no older generation. When rotation keeps fewer generations, each older
one is removed only after the newest and every other kept one are checked again
just before the removal; if one of them has changed, nothing more is removed
and the error says how many older generations had already gone.

`backup.keep` applies to the configured `backup.destination` only. A
`backup-now --destination` that names another folder removes no older backup
there, and it does not count as a run of the schedule: the next run, the last
good backup and the failures that `backup-status` shows stay as they were.

Every generation is a complete archive, and an older one is removed only after
the new one is published and read back. A folder that rotates therefore needs
room for `keep` + 1 complete archives: eight with the default of 7, or about
40 GB when one archive is 5 GB. The need that a run checks, and
`spaceNeeds` reports, is for one archive. On a network share or a volume that
ignores ownership (exFAT, for example) nothing is removed, whatever `keep`
says, so the need keeps growing until you delete old backups yourself.

`backup-status` shows this beside the last good backup as `retentionCode`:
`backup_retention_unprotected` on such a volume, and
`backup_retention_incomplete` when a removal failed or a file was set aside.
It is empty when the folder holds what `keep` says. The `backup-now` report
carries the same code, with the details in `rotationError`.

Rotation keeps some files outside the keep count and names them in
`rotationError`: files that do not open with the current recovery password
(after a password change, the whole older set), files that cannot be opened as
a backup, and backups dated after the newest one because a clock was wrong. The
new backup is still good.

A run always reads its new backup back in full, and the old one it is about to
remove. A kept backup is read again only when a removal depends on it and its
file has changed or was last read more than 30 days ago. The Hub notes these
reads in `backup-archive-reads.json` in its data folder; without that file, the
next removal reads every kept backup once more. Use `verify-backup` to check a
copy you rely on.

The data backup contains the catalogue and all referenced immutable packs,
including active or retained PhysicalV3, changed-set, and prepared-map packs.
A missing or damaged one of these stops the backup. A file in the pack folder
that nothing references is not history: it is left out, damaged or not, and
the report counts it in `unreferencedPacks`. `repair` removes such files.
Packs of an expired older version that the service has yet to remove by itself
are left out too, and not counted.
It holds no vehicle account sign-in: the credential rows, with their encrypted
tokens, are removed from the copy before it is written. Pairing invitations and
active device authority are removed too.
It excludes the source application decryption key, cursor-signing key, TLS identity,
configuration, and service state. A restore does not need the excluded keys
from the old host: it generates a new cursor-signing key itself (see
[Restore](#restore)).

A history-only Hub's catalogue also holds its saved history source: the
recorder's password-free URL, the selected car and the path of the reader
password file. That is how the restored Hub knows where to refresh from. The
password itself is never in a backup, and neither is a private key. For a
whole new host, see [Restore onto a clean host](#restore-onto-a-clean-host-debian).

A backup has no fixed limit on its number of files. The bundle streams them
one at a time, each with its own path, size and SHA-256 digest; its manifest
records only how many files and bytes follow, and `verify-backup` and
`restore-data` check every file as it arrives and the totals at the end. So
backup and restore use the same memory whether the Hub holds a few hundred
packs or many thousands.

Bundles made before this format list every file in their manifest. They still
verify and restore when their data schema is one this build reads (see
[Which backups this build restores](#which-backups-this-build-restores)); the
manifest's format version tells the two apart. Such a bundle never held more than 4,096 files, and a listed manifest
above that bound is refused.

### Scratch space for a large catalogue

An encrypted backup copies the catalogue, removes the credential and pairing
rows from the copy and rebuilds it before encrypting it into the archive. A
catalogue up to about 192 MiB is copied in memory. A larger one is copied to a
scratch folder, which needs free space of about 2.6 times the catalogue plus
277 MiB (a 1.66 GB catalogue needs about 4.6 GB). Packs never pass through
scratch. The `backup` report's `spaceNeeds` names the catalogue, scratch and
destination needs and folders; a run that does not fit is refused before
anything is copied. When the scratch and the destination are on the same
filesystem, both needs must fit together.

Where the scratch goes:

- `backup.scratch_directory` in the configuration, when it is set: an existing
  folder of the service account with mode 0700, outside the data directory and
  the destination.
- Otherwise `TMPDIR`, when it names an absolute folder; the same rules apply.
- Otherwise, on Linux and in the container, the Hub's own folder
  `backup-scratch` in the data directory (`/var/lib/tesatlas-hub/backup-scratch`
  for the package). The Hub creates it with mode 0700 the first time it is
  needed, so the packaged service and `runuser -u tesatlas -- tesatlas-hub backup`
  need no setting.
- On the Mac, the user's temporary folder.

On the Mac the copy lives in an encrypted disk image. The run detaches it as
soon as the catalogue is in the archive, and also when it fails or is stopped.
A killed run cannot detach it. The image file stays unreadable without its key,
which nobody has, but the volume stays attached: until the Hub next starts, the
next backup runs or the Mac restarts, your own programs can read the copy under
`/Volumes`. Other accounts cannot.

On Linux an unprivileged service has no such volume, so the copy is plain
SQLite, kept the way the live catalogue itself is kept: in a folder with mode
0700 owned by the service account, its files 0600, on the same filesystem as
the data directory. A scratch folder on any other
filesystem (a separate disk, a `tmpfs`) is refused for a large catalogue. The
unsealed copy is removed as soon as the rebuilt copy exists, and the rebuilt
copy is unlinked as soon as the run has opened it, so during the long
encryption step no copy has a name on disk. Every error or cancellation
removes the run's folder. If the process is killed (power loss, `kill -9`, out
of memory) while it still holds a copy, the folder stays until the service
next starts or the next backup runs; both remove it. To remove it by hand,
stop the service and delete
`/var/lib/tesatlas-hub/backup-scratch/teslatlas-hub-backup-scratch-*`.

The archive format is the same on every platform: a backup made on Linux
verifies and restores with any Hub that reads this format and the backup's data
schema.

### Which backups this build restores

This build restores backups of data schemas 78 to 85, encrypted or plaintext.
`verify-backup` and `restore-data` refuse any other schema, and the error names
the backup's schema and this range. A backup of a newer schema needs the newer
build that wrote it.

A backup of a schema below 78 needs an earlier build. The source tagged
`v1.0.0` and `v2026.36.1` writes schema 57, so its backups are refused here. To
use one, restore it with an earlier build that reads its schema and also
supports schema 78, let that build upgrade the data, and make a new backup with
it. No tagged release of this repository does both; a build of source commit
`01f9490a` does, for backups of schema 52 and later (see
[Data from before schema 78](../releases/upgrade.md#data-from-before-schema-78)).
Data that an older Hub collected itself is still refused afterwards. Importing
again from the recorder brings back the history that the recorder still holds, but
not history that the Hub collected itself. Keep the old backup and the build that
wrote it.

### Older plaintext directory backups

Before encrypted backups, `backup` wrote a plaintext directory whose
completion marker is an unkeyed digest, so it is not authenticated. The schema
range above applies to these directories too.
`verify-backup` and `restore-data` refuse such a directory
(`plaintext_directory_refused`) unless you name that format with
`--plaintext-directory`; the flag is refused for an encrypted bundle. A new
backup in the older format needs its own command,
`backup-plaintext-directory --destination <new directory>`. Prefer the
encrypted default. This format has no file limit either: up to 4,096 files the
directory's manifest (`backup-v4.json`) lists every file, as earlier builds
expect; above that the manifest (`backup-v5.json`) names only the catalogue and
records how many files and bytes the directory holds, and `verify-backup` and
`restore-data` check every pack (named by its own digest), every no-op body and
the totals by walking the directory. Earlier builds cannot read a
`backup-v5.json` directory.

## Where scheduled encrypted backups read the recovery password

Scheduled encrypted backups (`[backup]` in the configuration) and `backup-now`
read the recovery password at each run; it is never part of the configuration,
a command line, an environment variable, a report or a log.

`backup.password_source` names the one place the service reads it, with no
fallback to the other:

- `"keychain"`: the Mac Keychain item below (macOS only; elsewhere the
  configuration is refused). `backup.password_file` is optional and only names
  the item's account; no file is read. Without it the account is
  `unattended-backup`. When the owner types a recovery password in the Mac
  app, the app saves it and only then writes `password_source = "keychain"`
  (keeping a configured account, otherwise its own path). Saving without a
  new password leaves a configured `"keychain"` or `"file"` source and its path
  as they are; a configuration with no `password_source` is read as the
  Keychain, so that save moves an earlier password file into the item and writes
  `password_source = "keychain"`, keeping the path.
- `"file"`: the file `backup.password_file` names, which is then required
  (Linux and Docker, see below). The Mac app never moves or rewrites a
  configured file source unless the owner types a new password, which switches
  it to the Keychain.
- Not set (a configuration written before this setting): the Keychain on the
  Mac, with `backup.password_file` as the item's account, and the file
  elsewhere; `backup.password_file` stays required while `backup.enabled` is
  true.
- Any other value is refused by the service; the app shows it and changes
  nothing.

How each source behaves:

- Mac: the item is a generic password in the owner's login keychain, service
  `uk.magrathean.tesatlas.hub.backup`, account the `backup.password_file`
  path or `unattended-backup` (no file is written there). The bundled service
  binary creates and owns it: the app runs
  `tesatlas-hub backup-password store --account <account>` and writes the
  password on its standard input, never as an argument (one final line end
  is dropped; every other byte is the password's own). The item
  therefore trusts the service binary only; the LaunchAgent (the same binary)
  reads it without a prompt, and the app and other programs are refused. A
  replacement changes the item's data in place, so the old password stays
  until the new one is saved, and the service reads it back before the app
  names the Keychain in the configuration. `backup-password compare` and
  `backup-password status` answer whether the item holds a given password or
  any usable one; neither prints it.
  The service never shows a prompt: when it cannot read the item (missing,
  keychain locked, a value that is not a usable password, or a service binary
  signed differently from the one that saved it) the run is refused with
  `backup_password_unavailable`, retried after the retry wait, and the app
  shows the message as the last failure. Save the recovery password again in
  Service details, Backups, to recreate the item.
- Stored and scheduled passwords are ones the recovery commands can take: a
  Keychain password has at least 12 characters and at most 1 KiB of UTF-8; a
  password file holds at most 1 KiB of UTF-8 and is not empty. A password with
  a line end or NUL byte inside is kept exactly and given back to
  `verify-backup` and `restore-data` as a password file after a `#pw-file`
  line. A password already in use keeps working, also after it moves into the
  Keychain. A newly typed password is one line.
- A `backup-password` file left by an earlier version beside `config.toml` is
  moved when the app opens or saves the Backups section and the configuration
  names it as the Keychain account. The app holds the file open, applies the
  service's checks (owner, mode 0600, no access control list entry that allows
  another account), and asks the service first: when the item already holds
  the same, usable password the move is finished; when it holds another
  password the item wins, the file stays and the app says so. Otherwise the
  service saves and reads back the password, and only then is the same,
  unchanged file removed: it is renamed aside to
  `.backup-password.removing-<id>`, checked again (the same file, holding the
  same bytes) and deleted, or put back. A file that changed or was replaced
  meanwhile, or one that cannot be removed, stays and the app shows why. If
  the app stops between the rename and the deletion, the next open finds the
  aside file and finishes the move with the same checks, or names the file's
  path. Until the move the service says the password is waiting to move and
  does not read the file.
- Signing: a Hub update keeps reading the item without a prompt only when the
  service binary is signed with the same Apple Development identity (the team
  and identifier that `macos/TesatlasHubApp/project.yml` names);
  `scripts/build-macos-app.sh` signs the embedded binary that way, with the
  hardened runtime: macOS then ignores library-injection variables for this binary,
  and another program cannot load its code into it to read the item. An unsigned or
  ad-hoc signed build is refused (`backup_password_unavailable`) until the password
  is saved again from that build.
- Linux and Docker (`password_source = "file"`): `backup.password_file` names
  an absolute path to a regular file the service account owns, mode 0600 or
  tighter, at most 1 KiB of UTF-8.
  The service refuses a file with any access control list entry that grants
  another account access (`setfacl -b` removes one; on macOS it lists the ACL
  of the opened file itself) with `backup_password_file_invalid`. A manual `backup-now --password-file` reads
  the file it names this way on every system.

## Restore onto a clean host (Debian)

This is the recovery path for a history-only Hub whose host is gone: a new
Debian 13 machine, the package, the encrypted backup, and the few things a
backup deliberately does not hold. It ends with a Hub that serves the same
drives and charges, refreshes from the recorder (`historyFreshness.outcome` is
`current`) and has its phones paired again. Run the commands as `root`.

### What comes back and what you provide

| | Comes back with `restore-data` | You provide on the new host |
|---|---|---|
| History | the catalogue and every pack: drives, charges, the car, the installation ID | nothing |
| Saved source | the recorder's URL (no password), the selected car and the **path** of the password file, plus the last refresh result | the reader password, in a file at that path (mode 0600, owned by `tesatlas`) |
| Recorder CA | not held | the CA certificate, when the URL says `sslmode=verify-full` |
| Configuration | not held | `/etc/tesatlas-hub/config.toml`: the packaged history-only example |
| TLS identity | not held; a new signing key for sync cursors is made by the restore | `lan-tls` for this host's address, if phones connect over your network |
| Paired phones | not held; every earlier bearer is refused | pair each phone again |

Why the backup stays this small, and no secret is added to it:

- The reader password stays out so that the backup password never unlocks the
  recorder, and a stolen backup never holds a credential.
- The TLS identity belongs to one address, and its pin is inside every pairing
  link. A new host has a new address and so needs a new identity anyway.
- Pairing records are bound to the sync-cursor signing key, which every restore
  replaces, so no old bearer could work on the restored Hub.

`restore-data` prints `savedHistorySource` with the URL and the password-file
path it brought back, and `hostInputsNotice` with this list. Hub never needs the
old host to be reachable.

### Keep with each backup

Keep these beside the encrypted backup file, in a place that survives the host:

- the recovery password (at least 12 characters);
- the reader password (in your password manager) and the path of its file;
- the recorder's CA certificate, if you use verified TLS;
- the values you set in [Choose the settings](../guides/install-debian.md#choose-the-settings):
  recorder address, port, database and car.

`config.toml` is not worth restoring from a copy: the packaged example is the
whole of a history-only configuration, and a copy with a `[tls]` section points
at certificate files that the new host does not have.

### Procedure

1. Install Debian 13 and the same or a newer package, with `apt`, as in
   [Install](../guides/install-debian.md#install). Do not import or enable
   anything. Copy the backup file to the machine (for example to `/root`).
   Set the same placeholders as in
   [Choose the settings](../guides/install-debian.md#choose-the-settings), plus
   `BACKUP_PASSWORD`.
2. Put the history-only configuration in place, as in
   [Configure history-only mode](../guides/install-debian.md#configure-history-only-mode).
3. Put the backup where the Hub's user can read it, verify it and restore it.
   The Hub reads a backup only from a folder and a file that belong to its user,
   so a file in `/root` is refused. `restore-data` needs a new folder: it cannot
   write into `/var/lib/tesatlas-hub`, which exists, so it restores to a folder
   beside it and you move that into place. The new package's own
   `/var/lib/tesatlas-hub` has no recorded data at this point. The package
   creates a private empty `imports` directory. Lock files and service
   state directories can also be present. Run this in the
   folder that holds the copied `.tlbk` file:

<!-- journey: clean-restore-stage -->
```sh
install -d -o tesatlas -g tesatlas -m 0700 /srv/tesatlas-hub-backups
install -o tesatlas -g tesatlas -m 0600 teslatlas-hub-backup-*.tlbk /srv/tesatlas-hub-backups/
BACKUP_FILE=$(ls -t /srv/tesatlas-hub-backups/*.tlbk | head -n 1)
```

<!-- journey: clean-restore -->
```sh
systemctl stop tesatlas-hub.service
install -d -o tesatlas -g tesatlas -m 0700 /srv/tesatlas-hub-restore
printf '%s\n' "$BACKUP_PASSWORD" | hub verify-backup --source "$BACKUP_FILE"
printf '%s\n' "$BACKUP_PASSWORD" | hub restore-data --source "$BACKUP_FILE" \
  --destination /srv/tesatlas-hub-restore/data
mv /var/lib/tesatlas-hub /var/lib/tesatlas-hub.empty
mv /srv/tesatlas-hub-restore/data /var/lib/tesatlas-hub
rmdir /srv/tesatlas-hub-restore
```

   The report ends with `"status":"data_restored"`, the same `generation` and
   `installationId` as `verify-backup`, and the `savedHistorySource` the Hub will
   use. Remove `/var/lib/tesatlas-hub.empty` once the Hub works.
4. Give the Hub the reader password at the path `savedHistorySource.passwordFile`
   names (the guide's `/etc/tesatlas-hub/source-password` unless you chose another),
   and trust the recorder's CA when the URL uses verified TLS:
   [Store the reader password](../guides/install-debian.md#store-the-reader-password)
   and [Choose how the Hub reaches the database](../guides/install-debian.md#choose-how-the-hub-reaches-the-database).
   Then check the recorder is reachable with the restored settings:
   [Check the source](../guides/install-debian.md#check-the-source).
5. Start the Hub and check it, with the same commands as
   [Start and check](../guides/install-debian.md#start-and-check). `hub status`
   must show the same car and `historyFreshness.outcome` `current`. The refresh runs
   at start: the first one can take a short while, and until it has run the
   status still shows the last result from the old host. Check
   `journalctl -u tesatlas-hub -n 50 --no-pager` for
   `history refresh finished outcome=Current`.
6. Optional, for phones: make a new identity and pair each phone again
   ([Pair a phone](../guides/install-debian.md#pair-a-phone-over-your-network)).

If the refresh does not become `current`, `hub status` names the cause in
`historyFreshness.reason`: `password_unreadable` is the password file (missing,
wrong owner or mode, or at another path than the saved one), `source_unavailable`
is the recorder, its network path or its certificate (a recorder that offers TLS with a
self-signed certificate fails here: see
[Choose how the Hub reaches the database](../guides/install-debian.md#choose-how-the-hub-reaches-the-database)). Repair it, then restart
(`systemctl restart tesatlas-hub.service`): a refresh that needs attention is retried
only every 30 minutes, and a restart refreshes at once.

### When `restore-data` refuses

Each refusal names the folder and the repair:

| Code | Cause | Repair |
|---|---|---|
| `home_missing` | `/var/lib/tesatlas-hub` does not exist (a purged package) | `install -d -o tesatlas -g tesatlas -m 0700 /var/lib/tesatlas-hub`, or reinstall the package |
| `home_not_owned` | the folder belongs to another account, typically because root created it or ran the command | for a folder inside the Hub's own data folder that could be opened: `chown -R tesatlas:tesatlas <that folder>`, and run the Hub commands as `runuser -u tesatlas -- ...` (which sets the service user's own `HOME`). For any other folder (`/root` or anything under it, another account's home, `/tmp`, a folder that cannot be opened): never change its owner; run as the service user, or make a dedicated home with `install -d -o tesatlas -g tesatlas -m 0700 /var/lib/tesatlas-hub` |
| `home_not_writable` | its owner cannot write to it | `chmod u+w` on the folder, as the owner |
| `destination_parent_missing` | the folder that should hold the restored directory does not exist | `install -d -o tesatlas -g tesatlas -m 0700 <folder>` |
| `destination_not_owned` | that folder belongs to another account or others can write to it | for any folder: never change its owner or mode (`/var/backups`, `/etc/...`, `/tmp`, `/root`, a login account's home and any other folder outside the Hub's own data folder are not the Hub's to change); run `install -d -o tesatlas -g tesatlas -m 0700 /srv/tesatlas-hub-backups` and use that folder instead |
| `destination_exists` | the destination is not new, as `/var/lib/tesatlas-hub` never is | restore to a new name and move it in, as in step 3 |

## Export recovery credentials

Keep Hub running. Close the collection window and wait for `window status`
to report `closed` before exporting; resolve a close or handback failure
before continuing. A stopped service refuses the export before reading its
recovery key file.

Create a private export directory, then create a random raw 32-byte key in a
mode-0600 file and export a separately encrypted credential bundle:

```sh
sudo install -d -o tesatlas -g tesatlas -m 0700 \
  /srv/tesatlas-hub-recovery
runuser -u tesatlas -- sh -c \
  'umask 077; openssl rand 32 > /srv/tesatlas-hub-recovery/tesatlas-recovery.key'
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml export-recovery-credentials \
  --destination /srv/tesatlas-hub-recovery/tesatlas-credentials.tthcr \
  --recovery-key-file /srv/tesatlas-hub-recovery/tesatlas-recovery.key
```

Store the data backup, encrypted credential export, and raw recovery key in
separate security domains after export. In particular, move the raw key off the
Hub host; do not leave it beside the encrypted credential bundle.

After the credential export completes, stop the Debian service before creating
an offline data backup. Once that backup is verified, restart the service and
verify that systemd kept it active. Inspect its recent log before treating
collection as resumed:

```sh
sudo systemctl start tesatlas-hub.service
sudo systemctl is-active --quiet tesatlas-hub.service
sudo journalctl -u tesatlas-hub.service -n 50 --no-pager
```

## Restore

Stop the packaged service, then restore data into a new directory that does
not exist yet. The command asks for the recovery password as `backup` does; a
wrong password is refused before anything is written:

```sh
sudo systemctl stop tesatlas-hub.service
sudo install -d -o tesatlas -g tesatlas -m 0700 \
  /srv/tesatlas-hub-restore
runuser -u tesatlas -- /usr/bin/tesatlas-hub restore-data \
  --source /srv/tesatlas-hub-backups/teslatlas-hub-backup-<time>-<generation>.tlbk \
  --destination /srv/tesatlas-hub-restore/hub-data
```

Fleet request counts and reservations come from the backup, as the restore report explains in `fleetRequestCountsNotice`. A backup from earlier in the same UTC calendar month omits requests billed after it was made, so total spending can exceed the intended local monthly cap. A backup from before request counting was introduced contains no saved counts. Restore does not force a new cap stop. Before restarting Fleet polling, account for requests already billed when setting `monthly_cap_cents` for the rest of the month. Tesla's billing remains authoritative. A preserved collector lease is converted into a collection gap in the copied catalogue; the restored Hub's first collector start closes that gap.

A restored Hub has no vehicle account sign-in. No data backup holds one, and `restore-data`
also removes any that an older backup still carried. If this Hub collects from the vehicle
account, sign in again after every restore (`setup` for the Owner API, `setup-fleet` for
Fleet), before the readiness check below. A history-only Hub has no such sign-in and needs none.

A restored Hub also does not take over a login from the source application.
The backup cannot show whether that login was used after the backup was made, so
[`take-over-source-token`](../releases/migration.md#command-line-take-over)
answers `fresh_sign_in_required`, even if this Hub never used it. Sign in with
Tesla in the Hub instead; on a server without a screen, with
[`setup begin` and `setup complete`](collection-windows.md#sign-in-again-on-a-server-without-a-screen).
The mark stays with the data and with its later
backups: `status` shows `opaqueLegacyFences` of 1 or more, which `legacyFences`
does not count, and `tokenEntryRequiresSignIn` as true. Signing in at the Hub and recording work as
before. A restore made by an earlier version left no mark. A new, empty data
directory holds none either and cannot know of an earlier use.

Copy the packaged configuration to a separate recovery file. The shell's
no-clobber option makes this fail if the recovery file already exists; the
installed configuration remains unchanged. Edit only the recovery copy and set
its `data_dir` to `/srv/tesatlas-hub-restore/hub-data`:

```sh
sudo sh -c '
  set -euC
  umask 027
  cat /etc/tesatlas-hub/config.toml \
    > /etc/tesatlas-hub/recovery-config.toml
  chown root:tesatlas /etc/tesatlas-hub/recovery-config.toml
'
sudoedit /etc/tesatlas-hub/recovery-config.toml
```

The restore needs no credential export from the old host. When the backup
holds signed sync history, `restore-data` writes a new cursor-signing key into
the restored directory (`secrets/hub-cursor.key`, mode 0600) and re-signs every
stored sync cursor and schema 2.2 no-op body under it, with the same contents
otherwise. History rows and packs are unchanged. The physical (schema 2.2)
snapshots are re-signed the same way; because a snapshot's receipt ID is
derived from its signed manifest, each current and retained snapshot gets a
new receipt ID, while its snapshot ID, sequence and packs stay the same. The
stored changed-set (delta) answers name the old receipt IDs and are dropped: a
request from a retained snapshot gets the signed full replacement instead. The
prepared map month of each current snapshot is issued again under the new key,
from its own rows, and is available as soon as a device has paired again; a
prepared month of an older snapshot is dropped, as it is never served. This
happens in the private staging directory before the restored directory
appears, so an interrupted restore leaves no destination behind: run it again.
The manifests are re-signed one at a time, so a long history needs no more
memory than a short one.

A restore reads every pack back from disk once, just before the restored
directory appears. With several gigabytes on a small machine this takes a
while, and the command prints nothing until it ends.

The folder that will hold the restored directory must belong to the Hub's user,
be on a volume that enforces ownership and permit writes only by that user.
Both restore formats write into a new owner-only staging tree and publish it
under the requested name without replacing an existing entry. Before writing,
the restore checks space for the files and their allocation and metadata
overhead. Allow room for a second copy of the catalogue while SQLite rebuilds
it. The packs need space only once. A plaintext directory backup also needs
this extra catalogue space.

For a streamed encrypted archive the catalogue size becomes known at its
file record. The Hub includes it in the budget before writing that file.
Encrypted restore also checks before each file that the rest will fit with
a reserve to spare. Both restore formats recheck space just before rebuilding
the catalogue. If the volume fills, the restore reports an error.
A refused or stopped restore leaves pre-existing output intact and discards its
own staging where possible. A crash, a power loss or `kill -9` can leave the
staging behind: a folder named `.teslatlas-encrypted-restore-<id>.staging`
beside the destination, mode 0700, with some or all of the decrypted history.
The next encrypted restore into the same folder leaves it alone, because it
cannot prove whose it is, but names it: in `unfinishedRestores` of its report,
and in the error when space is short. Check that no restore is running, then
delete it.

For a plaintext directory restore, retry with the same source and destination.
After verifying the generation, the Hub checks for its own interrupted copy
before measuring free space. It requires an exclusive lock and a matching
record of the source path, manifest, destination and staging directories.
Active copies, older unmarked staging, changed trees and completed outputs
stay in place. If space is still short, inspect the remaining entries and
confirm the original operation has stopped before intervening.

A backup without any signed sync state gets its key
when the restored Hub first starts.

Every device paired before the restore is refused afterwards: its bearer no
longer exists and its sync cursor no longer verifies. Pair each device again;
it then downloads a fresh snapshot. The manifest-signing key, and with it the
signature `key_id`, changes with the cursor key. `restore-recovery-credentials`
is not part of this procedure; it refuses to write into a restored directory
that already has a `secrets` directory.

The packaged unit reads `/etc/tesatlas-hub/config.toml` and can write only
under `/var/lib/tesatlas-hub`. Add a separate no-clobber systemd drop-in that
starts the Hub with the recovery configuration and grants write access to the
restored data directory. This leaves the packaged unit and original data path
unchanged:

```sh
sudo install -d -o root -g root -m 0755 \
  /etc/systemd/system/tesatlas-hub.service.d
sudo sh -c '
  set -euC
  umask 022
  cat > /etc/systemd/system/tesatlas-hub.service.d/90-recovery.conf
' <<'EOF'
[Service]
ExecStart=
ExecStart=/usr/bin/tesatlas-hub --config /etc/tesatlas-hub/recovery-config.toml serve
ReadWritePaths=/srv/tesatlas-hub-restore/hub-data
EOF
sudo systemctl daemon-reload
sudo systemctl cat tesatlas-hub.service
```

Confirm that `systemctl cat` shows both recovery overrides, then start the
service and check its state, recent log, and Hub readiness. The final command
must report `"ready": true` before recovery is treated as complete (after signing in again,
if this Hub collects from the vehicle account):

```sh
sudo systemctl start tesatlas-hub.service
sudo systemctl is-active --quiet tesatlas-hub.service
sudo journalctl -u tesatlas-hub.service -n 50 --no-pager
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/recovery-config.toml status
```

Pair devices again and prove a fresh observation before declaring recovery
complete.

On macOS, keep Hub running with a closed collection window for credential
export or restore. Choose **Stop Hub** in the app before offline data backup
or data restore. Run those commands as the signed-in user with the app-embedded
binary and per-user configuration paths documented in
[CLI reference](../guides/cli.md#platform-invocation). After an offline operation,
restart only once the command has completed and the intended data and
configuration have been checked.

## Missing or damaged pack of the current PhysicalV3 head

When a pack file of the current public head is missing, truncated or changed,
the Hub logs the problem and the recovery action. The warning omits the pack
digest. The next import or window hand-back repairs the damage automatically.
If the rows did not change, it builds the file again under the
same name. If they did, it publishes a complete new head, and devices download
that head in full. The damaged head is not kept as a retained predecessor, so
backups work again from that moment. No catalogue row has to be edited.

## Interrupted PhysicalV3 publication

Ordinary PhysicalV3 replacement now commits its public head, retained predecessor
and optional changed-set in one catalogue transaction. A failure before commit
keeps the previous public head; a completed commit exposes the complete successor.
Its immutable packs are verified before admission and remain covered by normal
backup verification.

A store interrupted by the older two-transaction publication path can contain a
`blocked_rotation` head. Retrying the import verifies the exact persisted candidate
and predecessor packs before activating that candidate. If source history has
advanced, the verified candidate is activated first and becomes the predecessor
of the new publication. Existing signed identities and retained reader receipts
are preserved.

Automatic recovery requires that retained predecessor to remain within the
existing 24-hour retention window. An expired predecessor, corrupt artifact or
binding mismatch remains a failed publication; changing the clock, extending
receipt expiry or editing catalogue rows is not a supported repair. Preserve the
affected store and receipts. A verified backup restored into a new directory can
provide a known-good recovery point through the procedure above; recovery of an
expired blocked state without such a backup requires a separately reviewed repair
design. The new atomic production path prevents this gap for future replacements.
