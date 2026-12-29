# Changelog

All notable released changes are recorded here. From 2026.36.1, Hub follows
[calendar versioning](versioning.md): `YEAR.WEEK.REVISION`.

## Unreleased

### Toolchain and dependencies

- The full gate now counts each Rust test once when a test runs itself again
  in a child process. The checks and their exit codes stay the same.
- Release builds call the sign-in storage check directly. This clears a
  Clippy warning and keeps the same clean-up after a failed write.
- The Hub builds with Rust 1.101.0. The minimum Rust version is still 1.98.1.
  The Docker builder stays on Rust 1.100.1 until its official image has 1.101.
- The Home Assistant integration is now tested against Home Assistant 2026.12.3
  with the official `pytest-homeassistant` plugin, and its Compose example pins
  that version. The minimum version is still 2026.8.3 and is still tested.
  The local checks use separate environments so the two versions load their
  own pytest plugins.
- The source manifest test now compares different file modes even when new
  files are private by default.
- The Hub uses one cryptography library for TLS and its certificates, `aws-lc-rs`.
  `ring` is no longer built in. Existing keys and certificates stay valid.
- The TypeScript client has no runtime dependencies any more.
- The Linux recording reserve now builds as its own module. Its size and the
  rules for releasing disk space are unchanged.
- SQLite stays at 3.54.0 and `rusqlite` at 0.41.0. The published contract for
  prepared map packs admits no newer SQLite writer.
- The repository name check now waits for a match before aligning normalised
  Unicode text with the original. It still searches both raw and decoded text.

### Mac app tests

- The full Mac app test script now runs the tests in US English, as the focused
  script does. Twelve tests also read the wording they expect from the app's
  strings, so they pass on a Mac set to British English. The app is unchanged.
- The tests now build in Swift language mode 6, as the app does, so the compiler
  checks them for data races too.
- The Mac app now passes the selected view to accessibility announcements and
  decodes system buffers up to the first zero byte. A test captures the alert
  instead of closing a modal window from a background thread.

### Packaging

- `scripts/build-deb.sh` now stops when it is interrupted. Before, a signal at
  the wrong moment could still give a package that had the service unit but no
  Hub program. A package already at the output path now stays as it was until
  the new one is complete.

### Mac app text

- In Bengali, Catalan, Croatian and Hindi, 314 of the app's texts no longer start
  with a row number and a bar, such as `77|` on the history heading at first run.
  The translations themselves are unchanged.
- The Mac tests check that every language shows the required recorder
  version in all eight setup messages.

### Data, sign-in and service

- The Fleet setup guide now explains when Linux can start polling, how
  always-on collection works and which details the status command shows.
- The service now reports recording decisions, route requests, repairs and sync
  failures without including the car’s identifier or the address of the request.
  Timings, counts and the reasons for refusals remain available.
- With the legacy sign-in, the running collector now logs
  `legacy car list accepted` at `INFO` for the first car list that it accepts,
  and again for the first one after the stored sign-in changes. The
  [runbook](../operations/runbook.md#accepted-car-lists-with-the-legacy-sign-in)
  says how to read these lines.
- When the Hub cannot open or verify a new history pack before publication,
  it now tries to remove the unused file. Packs already in use stay in place.
- After a restore from a backup taken during a collection window, a temporary
  write failure at start no longer leaves the restored drive or charge open
  until a restart or an import. The Hub tries again while no window is open and
  opens none until the session is closed. An always-on Hub still tries only at
  its start. See
  [collection windows](../operations/collection-windows.md#how-a-window-works).
- After an import on an installation that is not history-only, a paired client
  could still get a drive's earlier points, and `304 Not Modified` for them,
  although the recorder had corrected the drive. The import now drops each stored
  route that differs from the positions it read, in the same commit. Such a drive
  then answers `503 service_unavailable`, and its exported track is `not held` or
  `partly held`. Only a history-only refresh or rebuild reads the route again, so
  on this kind of installation it stays unavailable. The other routes stay.
- On opening the live overlay, the Hub syncs the directories holding
  the App's history packs before it opens the journal. If the sync fails,
  the App receives its packs on the usual rebuild schedule. A later start
  retries the sync even when the directories already exist.
- `control pause`, `control resume` and `control settings` now hold when the Hub,
  or its setup, is talking to Tesla at that moment. Before, the Hub could write
  its earlier copy of the car's settings back, so it went on reading a car
  although the command had answered `paused`. The same could undo every other
  setting except `suspend_min`.
- When always-on recording starts after an import, the first parked position
  can interrupt access to the imported history. The Hub now asks to prepare
  that history again without waiting for a drive to end. It still checks the
  imported history and keeps unfinished recording out of the prepared files.
- A new Hub no longer withdraws a car's history from a paired App after the first
  read of the car. If the Hub had prepared the history before that read,
  `status` said `head_refused` until a drive or charge closed, a new state of the
  car had waited six hours, or the Hub restarted.
- When the recorder edits or removes stored positions, including those in a
  recent drive or charge, the Hub can now schedule fresh history for a paired
  App. A correction can wait for the next full comparison and the daily
  publication. Appending positions above unchanged ones does not cause this.
- The history projection revision is now 9. A Hub that refreshes history from
  the recorder rebuilds it once after the upgrade, even if the source has not
  changed. This is meant to bring old corrections to parked positions into the
  Hub's own copy and to a paired App. See [upgrade](upgrade.md#upgrade).
- A stream that keeps reconnecting briefly with only an old reading now counts
  as failing, so an idle car's next drive can be seen sooner. A car that stays
  parked and online may then get more reads and use more energy. See
  [configuration](../guides/configuration.md).
- A changed `suspend_after_idle_min` now also applies to a parked car's first
  idle window, before the Hub has seen the car in use. The new length counts
  from when that window started. A wake read's short watch keeps its own time.
- `status` now shows the full source revision of the program you ran in
  `sourceCommit` so you can tell builds of the same version apart. The value
  is `null` if the build supplied no revision. A running service may still
  use an earlier build.
- The current source now reads the usable battery level of the recorder's latest
  position, as well as the battery level. Before, a current view fed only by the
  recorder showed no usable level. A newer position without a usable level no
  longer brings back an older value or clears the field.
- A late Owner API reply can show Park without saying when the car stopped.
  If the Hub has since received and stored a moving stream position, it skips
  that Park and any plug reading without a later time. It keeps the other
  readings, including the battery level, and the original reply.
- The Hub now fetches every Legacy login from Tesla's sign-in service, at sign-in
  and at each renewal, over HTTP/2 and TLS 1.3. Public reports say that since
  12 June 2026 the Owner API refuses, with a 403 that names the Fleet API, access
  tokens issued over HTTP/1.1 or an older TLS. A connection that cannot do both
  now fails before the code or token is sent, and the HTTP library no longer
  sends such a request again by itself. The Owner API on Tesla's own hosts needs TLS 1.3 too. The Fleet
  sign-in and Fleet API connections are unchanged. See
  [Sign-in endpoint and region](../guides/configuration.md#sign-in-endpoint-and-region).
- In Fleet polling, a host clock that jumps over a month no longer opens the month
  after it early, which could let the Hub spend a second monthly cap inside one
  calendar month. Time asleep now counts towards the month, so it changes on time on
  a host that sleeps. After a paused virtual machine, or a start with an old date, the
  Hub can now stay in an earlier month until the second change of month rather than
  the first; restart it once the date is right, and again after further pauses. The expected month's cost is no longer
  shown below the cost already counted. See
  [configuration](../guides/configuration.md).
- A Hub restored from a backup no longer takes over the source application's
  login: `take-over-source-token` answers `fresh_sign_in_required`, because the
  backup cannot show whether that login has been used since. Sign in with Tesla
  in the Hub, which works as before. `status` shows `tokenEntryRequiresSignIn`
  as true on a restored Hub from then on. A restore made by an earlier version
  left no such mark, and a new, empty data directory cannot know of an earlier
  use. See
  [Restore](../operations/backup-and-recovery.md#restore).
- So that a crash leaves no memory image on the disk, the program sets its core
  file size limit to zero when it starts, and the systemd unit and
  `compose.yaml` set it too. A host that pipes core dumps to a handler program
  may ignore the limit. To debug a crash from a core file you now need your own
  build without this limit.
- A second data directory no longer takes over a Tesla login while the first
  one cannot be read, for example after a permission or disk error. It takes it
  over only when the first store is gone. The
  [collection guide](../operations/collection-windows.md) now also says that an
  older copy of the data can still send a used refresh token, so sign in again
  after a restore.
- A new page,
  [Switch from mirroring to recording](../operations/switch-to-recording.md),
  orders the change of a Debian history-only Hub into the recorder, and the way
  back, with what you must see before each next step. Neither program comes
  back after a reboot before the step that says so, and a take-over refused
  because the recorder was still there sends you back to the last import.
- A sign-in that Tesla has accepted is no longer lost to a brief fault of the
  Hub's database or disk: storing the answer is tried up to three times, without
  asking Tesla again. A failed sync of the key file is not tried again. A Legacy
  sign-in that was never sent, for instance because no connection could be made,
  keeps its code; after `setup complete` the same address can be pasted again
  within 10 minutes. A code that was sent, or may have been, is still never sent
  twice.
- On Linux, `lan-tls --listen-ip` now also works for a Hub that records, so the
  certificate the phones pin can be renewed without going back to history only.
  A renewal still means pairing every phone again. See
  [Private LAN listener](../guides/configuration.md#private-lan-listener-for-a-history-only-hub).
- `status` now shows when the TLS certificate ends
  (`tlsCertificateExpiresAtMs`) and, from 30 days before, warns with
  `tlsCertificateWarning`, also while the service runs. `doctor` gives the same
  warning without failing, and `recording-check` adds `certificateWarning`
  without changing its answer. The advice follows the Hub's own certificate: the
  `lan-tls` command with your address and port only where that command made it.
  [Install on Debian](../guides/install-debian.md#renew-the-certificate) has the
  renewal steps. They restart the Hub only when this machine has the address,
  and [Go back](../operations/switch-to-recording.md#go-back) now keeps the
  renewed certificate and address instead of restoring the old ones. It keeps
  the earlier history-only configuration beside them. The renewal steps also work
  with port 443, can be run again after a failed start, and report success only
  when the Hub's own process listens.
- A renewed Tesla sign-in that could not be written, for example on a full disk,
  is no longer lost when a run of the collector ends while the Hub keeps running.
  The next run writes it before it starts, so collection resumes by itself once
  storage works. Until then the Hub logs `refreshed_login_not_stored`, and its
  stored status no longer says that it is collecting, if the store accepts that
  write. A renewal that was never sent, or that Tesla answered with an error, and
  whose record could not be closed at once, is closed later, also by the next run:
  a passing failure no longer asks you to sign in again, unless the Hub lost
  access to its data folder, and a rejected refresh token stays rejected. For a
  Fleet login this covers only a renewal that was never sent. A Hub that stops or
  crashes before the write still needs a new sign-in.
- A `collector retry` after a sign-out caused by a rejected access token no
  longer asks you to sign in again because the record of Tesla's answer was still
  to be written. It writes that record first, and likewise cancels a renewal that
  was never sent. While the store cannot write this, or cannot be read, the
  sign-out stays and you can retry later.
- When a start lifts a refusal of the Owner API sign-in, after a new sign-in or a
  configuration change, and the store cannot be read, that start now fails and the
  Hub tries again. Until a start succeeds, the sign-in can still appear
  `ready`. The next successful start asks you to sign in again if Tesla
  rejected the refresh token.
- When Tesla rejected an Owner API refresh token and the answer was recorded only
  after its run of the collector had ended, the status could show `ready`. It now
  asks you to sign in again.
- After `take-over-source-token` you can go back to history-only. Sign out under
  the configuration you took the login over with, then switch: the history-only
  start no longer refuses the key file that sign-out leaves, or the files of
  closed collection windows, once neither login slot holds anything. It checks
  this also when the key file has been moved away, so a login of an older format
  is no longer missed. A sign-out that fails after removing the login still says
  whether the source application's copy may be spent. Its refusals and the refused `control sign-out` in
  history-only mode now name the way out, and `control sign-out` says whether the
  source application's copy of the login may be spent. See
  [Going back to a history-only Hub](migration.md#going-back-to-a-history-only-hub).
- A Hub that changes from history only to recording no longer overwrites a finished
  drive or charge. A large history that was first imported while a drive or charge
  was running kept it as open after the recorder had finished it, and recording
  later closed it again from the older rows. A history refresh now retires it, and
  so does the start of always-on recording when the history already holds the
  finished row. A row that was already overwritten is not put back by this change.
  A car whose stored session cannot be read at that start is left as it is, and
  does not stop recording from starting for the others.
- A new `control export-history` command writes the drives and charges of a
  chosen period into a folder of CSV and GPX files, with a summary and a
  manifest of checksums, readable without any other program. It reads only and
  works while the service runs. It names every drive whose track the database
  does not wholly hold, stops before free space falls below 512 MiB, and
  removes what it made when it fails. See the
  [command-line guide](../guides/cli.md#export-a-period-of-history).
- `control export-gpx` now reads the stored routes of imported drives. It no
  longer prints an empty track with exit status 0 for a drive whose positions
  it does not hold: it exits 1 when the database does not hold the whole track.
- After an ordinary migration, which saves no refresh checkpoint, the positions
  of an imported drive that the Hub does not hold now answer
  `503 service_unavailable`, as the [API guide](../guides/api.md) says. They were
  a successful empty page, which looked like a drive without a track.
- The debug log of the live stream no longer shows the car's stream number when the
  server repeats it inside an error word.
- At the charge limit a plugged-in car can alternate between charging at
  zero power and reporting that it has finished. Once the first charge has
  ended, the Hub now leaves out an empty repeat when the readings show no
  energy or power and no cost applies. It keeps timed charges that cost
  money or still need a rate. Existing history and imported charges stay
  as they were.
- The Hub reports a charge opening, closing or being discarded only after
  the store accepts the transaction. For more than 32 changes in one
  transaction, the log gives the first 32 and a count of the rest.
- One low reading of the car's energy counter while a charge is paused or complete no
  longer splits the charge or counts its energy twice. As for a running charge, the
  fall now waits for the next charge reading. Two low readings in a row are still read
  as a new charging session, and so is a single one when the next reading has no figure,
  or when the figure is so small, or was last read so long ago, that a new session could
  have charged back to it. A low reading that comes with a higher battery level does
  not wait: it takes effect at once, even when the fall is small. So does a low reading
  of a charge taken over from an import whose newest reading was already a low one.
- A library function now turns recorded or synthetic Fleet Telemetry messages
  into drives and charges in a data directory of its own. It is a first step: the
  Hub still has no telemetry listener or setting, and no command that replays
  into a data directory. A growing
  export must keep every earlier envelope byte for byte once its first rows are
  stored. See
  [Fleet Telemetry](../architecture/fleet-telemetry.md#a-growing-export).
- That replay now follows Tesla's published signal names, keeps one charge's
  readings out of the next, forgets everything at a lost connection, keeps a
  connected car in Drive in one drive, and stores what the current summary needs.
  An unreadable value empties one signal instead of stopping the replay, and
  `serve` refuses to start on a replay's data directory.
- The replay no longer loses the gear, and with it the rest of a drive, when a
  car replaces its connection. Only the end of the last open connection, with no
  new one within 30 seconds, loses what the car reported.
- The replay now keeps a charge in one piece after a Park that was never
  received, forgets an unreported connection after a long silence, keeps the
  energy of a charge that goes on after a loss, and no longer counts the old
  counter of an unplugged charge again. It registers the car and stores the
  recording in one transaction. A failed first replay leaves the directory
  available for another car. Like `serve`, `observe` refuses a replay's data directory.
- A car that replaces its connection without restating anything now keeps its
  drive and its charge whole. After a loss, a speed above zero confirms the gear
  of before, and a risen counter confirms a charge, also a paused one, with its
  odometer and so its place, also when the same message ends the charge.
- After a loss, that replay no longer gives a new charge the odometer, and so the
  place, of the old one once its counter passes the old figure: a counter that has
  fallen by more than 0.05 kWh forgets the old charge. A charging state in the
  same message as a risen counter no longer splits a charge after a long loss.
- After a lost connection, the replay no longer starts a new charge with the last
  counter of a charge that had completed, when the car sends that value again.
- Repeating or extending a recording that ends in a lost connection no longer
  stores earlier readings twice. Use an empty directory to fill earlier gaps.
- When the replay misses an unplug, a car that drives off now ends the charge
  and plug-in, so their readings no longer make a second charge at a later park.
  Repeated lost connections no longer turn the old counter of an ended charge
  into a new charge, and a charge stated again between two losses goes on. The
  drive also ends the charge when no charging state is known after a loss, so a
  counter sent again before the drive is not counted twice.
- A small fall in the battery energy counter of an active AC charge in a Fleet
  replay could split one session and add the running total again. The Hub now
  checks for a continuing charge before treating such a fall as a reset.
  Existing history stays as recorded.
- In a [Fleet replay](../architecture/fleet-telemetry.md), a position uses an
  odometer reading at most ten minutes old. A tyre pressure update or a rise
  in the charge counter after a lost connection no longer makes an old reading
  look new. This can leave out travel before the first new reading of a drive.
  To recalculate earlier drives, replay the complete, unchanged export into an
  empty directory.
- A library function now counts the recorded or synthetic Fleet Telemetry
  messages it is given, with signal entries for each UTC day, to help compare
  export settings. It writes nothing. The counts cannot establish delivery or a
  bill. The new `tesatlas-hub fleet-count` command prints such counts as JSON
  for an NDJSON export on standard input. See
  [the CLI reference](../guides/cli.md#count-a-fleet-telemetry-export).
- When reading a growing Fleet export, `replay_settled` now releases earlier
  decoded messages as it goes. Each call checks the complete input before
  opening the store and commits its changes together.
- The new `tesatlas-hub fleet-summary` command replays one final export from
  standard input in memory. It prints counts and totals of closed drives and
  charges, including their elapsed time, and shows whether either is still open.
  It creates no files and uses no network. It cannot show that an export is
  complete or what was billed. By default it sorts the full input. With
  `--ordered`, it processes time-ordered input while reading and rejects a kept
  message that is out of order. See
  [the CLI reference](../guides/cli.md#summarise-a-fleet-telemetry-export).
- `status` now says for each car whether its newest closed drives and charges can
  be fetched, since when not and why. `recording-check` prints this as a separate
  `delivery` field. Once any device is paired it judges every car that is not
  disabled, and exits 1 when one has not been fetchable for more than 90 minutes
  since the running service noticed it, not counting time in which the service
  did not look, such as an outage. A charge that is still running starts no such
  wait in a car that was never published. This covers a refused or damaged physical head, a full or
  repeatedly failing 1.x publication and a car that was never published. A failed
  publication of recorded data is logged with the class of its error, and
  `status` writes no log lines unless `RUST_LOG` is set, so that its output is
  one JSON document. See
  [delivery to the phone](../operations/runbook.md#delivery-to-the-phone).
- A new `recording-check` command tells a sleeping car from recording that has
  stopped. It prints one JSON line without identifiers and exits 1 when something
  is wrong or cannot be told. `status` now shows `lastContactMs` for each car in
  `recorderProgress`. See the
  [runbook](../operations/runbook.md#check-that-recording-has-not-stopped).
- A Hub, a collection window, an import or a Fleet key request (`setup-fleet
  public-key`, `setup-fleet register`) that starts just as another command lets go
  of its lock is no longer refused as busy now and then. This covers the host
  claim, the login claim, the locks an import holds and the lock on the Fleet key.
- A car that is put on hold after its recording stalled no longer makes the log
  say that the recorder alert is cleared. The alert stays, the hold and its
  reason are logged once, and it clears only when the car is current again.
- `recording-check` now judges a car in service on its contact, so a lost network
  or a refusal shows also when that is the only car. It reports `no_stored_login`
  instead of `collector_absent` or `collector_stale` when the Hub has no login.
- A passing refusal of the Owner API no longer stops collection until you act. The Hub
  asks for the car list after 10 minutes, again an hour later and then every 6 hours,
  also after a restart, and resumes on the first answer. `collector retry` asks once
  at once, at most once an hour. If the first check goes out 4 hours or more after the
  refusal, the next one is 6 hours later. A restart during a sign-in outage, or after
  the host clock was set back, keeps the step. A refusal or stop from the sign-in
  itself is not asked again, and a refusal recorded by an earlier version stays until
  you act.
- A car that still answers is no longer removed because two car lists left it out.
- A host clock that was more than about four hours ahead and is then corrected no
  longer holds back the next sign-in renewal for as long as it was wrong. A smaller
  lead is still waited out.
- A server without a screen can sign in again with the Legacy (Owner API) login:
  `setup begin` prints the address to open in any browser, and `setup complete`
  reads the address the browser lands on from a prompt or standard input. `setup`
  with ready-made sign-in material works as before. On Linux, set the
  `[collector]` interval first: the sign-in does not change it, and
  `setup complete` reports `collection_interval_unavailable` while it is 0.
- A repeat import now takes in a very large number of new or changed rows,
  such as several hundred thousand positions, when the disk has room. It used to
  fail every time with "database or disk is full". The room for changes now
  grows with the history, within `maximum_stage_bytes` and the free space. If
  the changes still do not fit, the Hub says that the import's working file
  reached its limit, and a background rebuild records `working_file_limit`.
- An import that cannot fit on the disk is now refused before it creates a store or
  key, with `insufficient_free_space`, the bytes needed, the bytes free and the folder.
  A Hub that collects asks as much as a rebuild; a history-only Hub asks for less, and
  warns when a repeat starts below the rebuild's figure. What an interrupted import left
  in its staging folders counts as free, because the next one removes it. A hand-back
  is refused before it unpacks its archive if that cannot fit, and before it builds a
  new history if that cannot, and a rebuild that runs short keeps the reason
  `insufficient_free_space` instead of `import_failed`.
- When a full sync history cannot be folded for lack of space, or an interrupted
  import cannot finish for that reason after a restart, the Hub now says so with
  `insufficient_free_space`. The import stays pending until there is room.
- A stop no longer cuts off a token exchange with Tesla, which could cost the
  sign-in: the Hub waits until the answer is stored, at most 65 seconds. A refresh
  that was cut off on one sign-in no longer blocks the other one after a restart.
- A full disk or a damaged history pack no longer stops the Hub from starting after
  an upgrade. The Debian package keeps such a Hub running with a warning, and
  `status` says when an upgrade is unfinished.
- A missing or damaged pack of a car's current history no longer stops later imports
  and hand-backs. The next one restores the file or publishes the history again, and
  the log reports the damage and the repair action without naming the pack.
- Encrypted backups carry only the packs that the catalogue references. A leftover
  file in the pack folder no longer enters a backup or stops one: the report counts
  it in `unreferencedPacks`, and `repair` removes it.
- The Debian package brings a commented example,
  `/usr/share/doc/tesatlas-hub/config.address-lookup.example.toml`, and the
  install guide shows how to switch address lookup on with it, what it sends and
  to whom. The packaged `config.toml` is unchanged. `doctor` counts the lookups
  that wait, are retried or were closed without an address, with the kind of the
  last error, and the service logs when lookups start to fail and when they work
  again, at most once an hour since it started.
- A fault in the address lookup, a taken command-socket path or another job that holds
  the publication gate no longer stops or delays recording. A frame met by a busy
  database while its stream stops is kept in always-on recording.
- On macOS, `control rotate-credential-key` no longer leaves the Hub switched off: it
  starts the Hub again, also when the rotation fails. On Linux, it and
  `control sign-out` refuse a wrong account before anything is stopped. The answer has
  `scrubPending` when data sealed under the old key is still in the write-ahead log.
- Setting the clock back no longer blocks collection, hides later drives or revives an
  expired pairing invitation.
- A collection-window or issuer ledger whose last line a full disk or a power loss cut
  short still works. The next entry replaces the line.
- An interrupted first start no longer leaves an empty local API token that blocks
  every later start. A signing key that is missing beside an unreadable catalogue
  waits for recovery instead of being replaced by a new one.
- On a Mac, a Hub that an update, full diagnostics or a change of address lookup
  stopped is started again after a crash of the app or a failed restart.
- A Hub that starts right after another one stopped is no longer refused as already
  running while a helper process of the first one is just starting.
- Signing in again works when the credential key file is damaged: the Hub keeps the
  file under another name and makes a new key.
- A car that was never imported no longer has its whole history loaded into memory for
  each new head.
- The Rust libraries were brought up to date. This closes seven published advisories in
  `serde_json`, `url`, `curve25519-dalek`, `rustix` and `tokio`.

### Check these after the upgrade

- `setup-fleet` now needs `state` as well as `code`, both copied from the address that
  Tesla redirects your browser to. A code without this sign-in's `state` is refused
  and not sent.
- `setup-fleet activate` on Linux checks the sign-in and the car. When the service may
  not change its configuration file, it names the line to add.
- A history-only Hub on a Mac can pair a phone. **Pair a phone…** picks a private IPv4
  address of the Mac and runs `lan-tls --listen-ip`, so give the Mac a fixed address.
  `lan-tls --host` stays for a Hub set up with the owner sign-in.
- The first history refresh after the upgrade rebuilds the whole imported history
  once, because the import rules changed. Allow space for it; the earlier history
  stays readable meanwhile.
- Home Assistant: there is a **Last telemetry** time now. The **Telemetry age** sensor
  stays where you had it and is off in a new installation, because it writes a new
  state at every poll. Disable it once no automation or dashboard uses it.
- Home Assistant: removing the integration or pairing it again now revokes the device
  that is no longer used. If the Hub cannot confirm it, the log says so; use
  `control revoke-device` on the Hub.
- The Hub no longer keeps the private half of its Fleet key. It removes one that an
  earlier version kept when you next save the public key, register or sign out; an
  earlier Hub then reports `fleet_partner_key_invalid`.
- `status` no longer prints `teslaEid`. `doctor` no longer lists `tokenPreservation`
  and `safety`, which could not fail, and passes again as soon as the stream has
  recovered from a crash or a refusal.
- `take-over-source-token` can refuse with `source_sessions_hidden`, when its database
  role may not see who else is connected. Use the source application's own role, or
  one with `pg_read_all_stats`.
- Once verified TLS was used with a history source, the Hub refuses to read it without
  TLS (`source_tls_declined`). If you turn TLS off on that server on purpose, import
  again.
- `scripts/build-deb.sh --output-dir` names a Debian package after its full version, so
  a new build no longer replaces the package kept for a rollback.
- Users without root access can now read the dependency notices in Debian
  packages even when the builder used a restrictive umask such as `077`.
- Docker: the image takes its public CA roots from a current, separately pinned Debian
  image. Rebuild it to get them; they no longer include emSign ECC Root CA - G3.

### Collection

- The two-step collector now reports every position it saved, including
  positions kept separately when a drive was too short. The stored history
  is unchanged.
- When several cars wake, the Owner collector can save each wake read
  separately. A driving car's stream can then start without waiting for
  another car to reply. Other due reads get a turn between wakes. A car
  with a pending state check keeps its usual read order.
- Fleet polling no longer counts the list of your cars as charged. Tesla's vehicle
  endpoints page, read on 2026-12-25, does not charge it; vehicle data reads are still
  charged. State checks now default to every 30 s (was 600 s) and the list to every
  300 s (was 3,600 s). One list covers every car, and it never wakes one. Set
  `state_poll_seconds` and `inventory_poll_seconds` to keep the old intervals.
- An ordinary month is now estimated at about $13.40 gross (was $22.32), and the default
  cap of 1,000 cents stops it around day 24 (was day 14). A cap of 1,340 cents or more
  covers it. More wakes are now seen, and each can lead to charged reads.
- State checks already counted this month stay in the counts but no longer add to the
  cost. A stop by the cap is lifted at the restart after the upgrade only if one data
  read now fits; if the data reads alone fill the cap, it stays.
- A car that the list no longer names is now marked removed no sooner than five minutes
  after the first list that leaves it out (was an hour), because the second absence
  counts only `inventory_poll_seconds` or more after the first. A "not found" answer to
  a read of the car can bring this forward.
- The cap does not apply to the list: under a cap of 0, lists go on until a charged read
  is refused.
- The Mac app's Fleet pages, switched off in this release, state the new figures.

- The log has one line when a charge starts and one when it ends, with the rule that
  did it, the car's charging state, the kind of reading, the power and the seconds since
  the previous sample. It names no car or place.
- The collector rests while a parked car's stream is silent, instead of running a full
  pass ten times a second. A stream that sends one frame and then goes silent no
  longer counts as stable.
- A reply older than the stored read is asked again after a normal interval, not at
  once. A rate-limit gap stays open across a restart until the wait ends.
- One car with an unusable name no longer makes the Fleet sign-in reject the whole
  vehicle list, and a car that waits for compaction no longer holds back the others.
- On a Hub set up with the Fleet sign-in, a terrain worker that stops during the
  start is reported as such, and no longer as a stopped lease renewal.
- Terrain: the second elevation source is asked for the file name that it publishes, a
  slow but steady download may finish, and a passing read error no longer deletes a
  cached tile.

With the direct owner sign-in and always-on recording on Linux:

- A drive refreshes temperature and tyre pressure every 15 seconds while the stream is
  healthy, not every 60, and an active fast charge is read every five seconds. This
  sends more requests to Tesla. Set `driving_stream_poll_seconds = 60` and
  `charging_poll_seconds = 10` to keep the earlier intervals.
- While every car sleeps, the vehicle list is asked for every 30 seconds, not every two:
  2,880 requests a day at most instead of 43,200. A drive that begins right after a
  wake can lose its first 30 seconds. Set `sleeping_poll_seconds` for another interval;
  a value that is already in the configuration stays.
- Positions that arrive late from the stream fill the gap they belong to in the same
  drive, also when a full reading came in between. They never move the end of the drive
  or the car's current position.
- After an abrupt end of the stream during a drive, the Hub reconnects sooner.
- A finished drive or charge is checked for publication at once.
- On a nearly full disk the Hub gives back its 32 MiB reserve in two halves, so a second
  burst of readings still has room.
- The database's write-ahead log shrinks to 4 MiB after a burst.

### Imports and history

- `source-check` now prints its JSON report on its own. If you enable logging
  with `RUST_LOG`, the messages go to standard error.
- Logs for the recorder check, import progress and handback now report counts,
  timings and outcomes without naming the car or its capture files. The selected
  car remains in the requested JSON report.
- The recorder check now notices edits to car or global settings without
  waiting for the next full history check.
- When a drive ends at a position shared with a charge, the Hub rebuilds
  the history if the live update cannot include that position. The open
  charge stays out of the published history.
- Mac setup recognises a stable recorder version with a hyphen in the build
  label, such as `4.6.0+build-12`. The database checks still apply.
- History import and Mac setup now require the [recorder 4.6.0
  schema](source-schema-compatibility.md#current-contract-schema-20261208120000).
  The Hub can still verify history it published from earlier supported releases.
  The new battery capacity setting participates in refresh checks and stays
  out of the existing schema 2.2 packs.
- When a recorder check needs confirmation, the command line now asks for
  consent to use the schema as evidence. The recorder release stays unknown.
- A repeated import with no open sessions now leaves the stored session and
  history revision alone when the source has made no progress. A later
  source watermark still advances the history.
- After a recording window, the Hub releases the temporary compressed copy of the
  history as soon as the working copy has been verified. The original stays available
  for a retry.
- When a later space check stops a history import, `migrate` now reports
  `insufficient_free_space` and keeps the byte counts. If history has already
  been saved, the message still says which publication needs to finish.
- Background refreshes and rebuilds now report `insufficient_free_space`
  when the updates writer refuses to prepare or publish a pack for lack of room.
- An import and a rebuild need much less temporary space and memory. On a tight disk the
  Hub measures its compressed copy before it writes it, and a first history is admitted
  one pack at a time.
- A repeated import of an unchanged history keeps the packs that phones already hold.
- During a bounded refresh, the Hub now discards each temporary full history
  pack after checking it. It still verifies every fragment and counts the
  same rows. A full history import can also discard these temporary packs
  when a published update from the Hub means the original base must be kept.
  It does the same while checking whether nearly full sync history needs
  to be folded. It still builds the complete candidate when a replacement
  base is possible.
- When a new import commits, or a history refresh changes drives or drops their
  routes, while the Hub is reading missing routes for that car, the Hub stops the
  earlier read. The next pass reads the missing routes from a fresh snapshot so a
  late result cannot put corrected points back as they were.
- Packs that a new head displaces, and small expired ones, are removed earlier. A pack
  that a head, a download, a backup or a phone within its retention needs always stays.
- An impossible reading of the recorder no longer stops an import. The reading is left
  empty, a position without a usable coordinate is left out, and the report counts
  both.
- A drive or charge of a minute or less that both the recorder and the Hub saw no
  longer appears twice. An old drive or charge that the recorder never closed no longer
  shows the car as driving or charging.
- Drives imported beside collection windows get their positions again, and when the Hub
  does not hold them the API says why. Drives and charges that the Hub recorded keep
  the geofence of their label in the App.
- An import removes what a killed one left, and keeps its working copy on the data
  volume with its space checked. A car without a positive EID or VID is imported.
- A rebuild that gives way to a backup really stops first, and one that has committed
  is not repeated. A new head builds only the months whose rows changed.
- For a car that was never imported, a change between online, asleep and offline is
  published within six hours, not at once, because each publication rebuilds the whole
  history. A finished drive or charge is still published straight away.
- The log says when a history source goes away and comes back, then once an hour, and
  no longer names its account, server, database or car.
- Storage cleanup removes published journal rows that nothing reads again. It now
  takes turns between cars and continues from the last committed batch. A long
  run of protected drives or charges could previously block every later row.
  Restarting the Hub starts the scan again. The same protection rules apply.
- A check for broken drives that finds gaps but may not repair them says so, instead of
  reporting that nothing needed repair. Drives in the imported base history cannot be
  repaired yet.
- `status` counts the rows that a history refresh left out because a figure is missing,
  in `historyFreshness.rowsLeftOut`.
- An imported drive with more than 500,000 positions no longer keeps older drives
  without their positions. The Hub leaves such a drive for last and reads it again
  later, in case the source was corrected. Until then its positions still answer
  `503 service_unavailable`.
- When the Hub retries a smaller group of routes, it now counts the positions
  already read from the discarded batch towards that refresh's budget.
- A full import no longer stays blocked after an upgrade when the sync history is full
  and an earlier import, read from the previous recorder release, was cut off before it
  finished publishing. The Hub first checks what that import left, then makes room beside
  it and keeps it until the new import replaces it. Rows the Hub collected stay.
  The Hub leaves the history alone if it finds duplicate or linked capture files,
  conflicting recorder versions or an import revision that changed during the fold.
  An interruption after publication but before cleanup can still be recovered.
  Recovery logs report the outcome without naming the car or the capture files.

### Backups

- Ctrl-C or SIGTERM during an offline backup or an encrypted restore cancels it and
  removes its working files first. Stopping the service ends a running backup
  promptly.
- `generate-backup-password` prints a strong recovery password. `backup-status` says in
  `retentionCode` when the backup folder holds more than `keep` allows, for example on a
  network share, where nothing is removed.
- An encrypted restore reads the packs back once instead of three times, uses no more
  memory for a long history, and names the staging that a killed one left behind.
- A failed or cancelled `backup` names the unfinished files that stay. Removing an old
  backup no longer reads every kept one again.

### Mac app

- The Mac app no longer builds hidden buttons and labels each time it creates
  a vehicle card. The card still shows the same information and selector.
- When a toolbar section has focus, the left and right arrow keys move between
  sections. The app tells VoiceOver which tab is selected. Tooltips and spoken
  help keep their translated wording after a refresh.
- The Mac app now records a history import that stops for lack of free space
  as `disk_space` when the Hub reports the reason before the disk is full.
- Appearance offers System, Light and Dark. Logs open at the newest service entries and
  can be searched, the Activity and Settings pages scroll, and diagnostics counts only
  real checks.
- The version warning asks the running service, and the Hub checks a changed
  configuration before the app saves it. The app and its service are signed with the
  hardened runtime, which keeps other programs' code out of the service that reads the
  backup password.
- After sign-in, the app shows the number of configured cars in the selected
  language and formats the number for the current region.
- The app no longer contains the Fleet command proxy and the telemetry receiver, which
  the Hub could not start. Building it no longer needs a Go toolchain.
- The Mac app builds without the warning about a redundant service file check.
- If a later version stored a history refresh result that this Hub does not know,
  Overview keeps the four history dates and shows a warning. It hid the dates before
  and could show that all was well.
- In British English, the app now announces that the Hub has started, stopped or
  restarted, not that it is about to. In British, Australian and Indian English, the
  privacy notes say that only known credentials, identifiers and sensitive values are
  redacted, and the vehicle controls message names the Tesla Fleet API, as the English
  text does.
- When the app moves a Hub from its earlier name and the running service takes more than
  five minutes to stop, Try Again now starts the Hub under its new name. Before, a stop
  that finished after the wait could leave the Hub off with no message. A service that you
  stopped with Stop Hub in the meantime stays stopped.

### API, clients and Docker

- `POST /v1/internal/fleet-telemetry` is gone. The Hub refuses a telemetry receiver in
  its configuration, so the route only ever answered `404`.
- A long database write no longer holds up other requests, and a device that is not
  paired can no longer use up the request slots and connections of paired ones.
- On the loopback listener, browsers can use the allowed origins, and pack bundles work
  for heads with stable chunks. A live wait answers `503` when the catalogue cannot be
  read, and live-step packs stay fetchable for an hour after a fold.
- The receiver sender check refuses numbers written as `1.0`. The hub-sync-v1
  correction supplement 1.4.2 completes the case list of 1.4.0; the wire format is
  unchanged.
- The [Docker guide](../guides/install-docker.md#back-up-upgrade-and-go-back) has a
  backup, upgrade, rollback and restore procedure. `TESATLAS_HUB_DATA_VOLUME` and
  `TESATLAS_HUB_HISTORY_DATA_VOLUME` select the data volume.

### Earlier in this version

- Migration takes over the source application's Tesla login after importing
  history, which sets up the selected car. With no car, `take-over-source-token`
  refuses with `history_import_required` and asks for the import first.
  The app discovers already stopped deployments. Stop the application containers,
  disconnect dashboards and other database clients, disable automatic restart
  and keep the source stopped; leave PostgreSQL running. Paste the encryption
  key once; Hub discards it and stores the validated pair encrypted as
  `source_token`, with Hub as its only refresher.
  Take-over is read-only and sends nothing to Tesla. Repeating it for the same
  login reports `already_taken_over` and writes nothing; a different login in
  the slot is refused. First refresh waits for a collection window. The app
  distinguishes an untouched login (`none_sent`), a refresh in progress
  (`attempt_recorded`, keep the source stopped until the outcome is known), a
  completed refresh (`completed`, Hub holds the login and the source copy no
  longer works) and a required new sign-in (`sign_in_required`). Only the first
  state permits returning to the source's stored login after signing out in
  Hub; the others need a new source sign-in. After an app restart or a dropped
  connection, take-over resumes without re-importing; reconnect repeats the
  stop check and asks for a server sign-in password again without keeping it.
  If take-over fails or is declined, **Sign in with Tesla Instead** starts Hub
  with collection off, awaiting ordinary sign-in, then collects inside an open
  window without a restart. The [migration guide](migration.md) covers recovery
  and returning to the source application. History-only imports remain
  credential-free.

- Stable bootstrap chunks are built only for a head published after the upgrade.
  An existing head never gains them, so hub-sync-v1@1.8.0 and 1.9.0 readers fall
  back to the head-bound manifest until the next head is published.
- The TypeScript SDK `readiness()` now throws `ProtocolValidationError` when the
  body `status` disagrees with the HTTP status (`ready` with 200, `not_ready`
  with 503).

- Import checks use `source-check` and `--accept-schema-evidence`. Earlier
  command/configuration names are refused with neutral replacement guidance.
  The earlier schema flag remains a hidden deprecated alias and emits one
  stderr warning; it can be removed in a later version.
- Store schema 78 renames Hub-owned import tables and the current position type,
  preserving historical raw payloads and digests. Import identities use
  `source_db`; the first keyless import uses `default`. Reuse an upgraded store's
  existing key or explicitly allow a distinct second source.

- Retired Edge delivery. A `[collector.edge]` table now fails with a clear error; remove
  it. `[collector.fleet_telemetry]` is refused as well, because the Hub uses the Fleet
  API for polling only. `status` no longer reports `edgeDelivery` and `doctor` no longer
  reports an `edge` collector block. The source-run `edge` development mode and the
  `edge-test-faults` feature are gone.
- Unchanged vehicle identities cause no registration writes.
- The collector-less publication task counts and logs one vehicle's failed store read
  once (with the Hub vehicle identifier) and goes on to the next vehicle; an error of the
  whole pass is logged once per back-off step. A v74 migration step that fails for any
  reason but the clock reports a migration error and rolls back.
- Store schema 73 adds the accumulator-state table; schema 74 copies the retired Edge
  loss evidence into `retired_delivery_gaps` and drops the six Edge tables. Older
  binaries refuse a store at these versions.
- Derived publication of pending work no longer waits for a collector: a Hub without an
  eligible collector publishes it when it starts serving and keeps checking while it
  serves, one bounded step at a time.
- Separated service readiness from collection attention. `/readyz` keeps its published
  bodies and six reasons; status, doctor and the Mac app show the one condition you can
  fix, including a usable sign-in that must be renewed, an unknown Fleet token refresh and
  a broken collector cadence.
- Loading a configuration no longer refuses a collector cadence that breaks a rule. An
  otherwise eligible Serve waits, holding its lease and collecting nothing, until the
  setting is corrected and the service restarted; a bounded `observe` refuses at once.
- Collector defaults changed: driving reads every 10 s (was 2.5 s), charging every 30 s
  (was 5 s), the vehicle list every 300 s (was 60 s), state checks of a sleeping car every
  30 s (was 21 min), updating every 120 s (was 15 s), request timeout 15 s (was 20 s),
  longest back-off 300 s (was 900 s). An owner relying on the defaults collects at a
  different density.
- Fleet polling now follows `[collector.fleet_polling]` (30, 120, 300 and 120 s) with a
  default monthly cap of 1,000 cents, which stops collection around day 24 of the month.
- A Legacy token without a readable issuer needs `stream_region`; a non-Tesla
  `owner_api_base_url` is Provider mode and needs `[collector.legacy_auth] token_url`.
  Otherwise the collector sends nothing (`collector_auth_configuration_error`).
- New commands `collector retry`, `collector resume <vehicle UUID>` and
  `collector gaps acknowledge`.
- A `max_backoff_seconds` at or above `offline_drive_timeout_seconds` (the previous
  default of 900, the old guide's example, or this release's default of 300 under a lower
  timeout) is moved to one second below it, with one `config_value_clamped` notice, for
  this release. The other limits now enforced
  are errors: `driving_poll_milliseconds` below 1000, `request_timeout_seconds` above 120,
  charging intervals of 600 s or more, and session intervals at or above the offline
  timeout.
- A Hub restored from a backup older than its last token renewal must sign in again and
  shows `collector_auth_terminal` until it does.
- Readers use the loaded configuration, and the sign-in state in force now (new
  credentials, a refusal's mode and the token's usability), without writing anything.
- Documented the restore of Fleet request counts and the `store_unavailable` sign-in
  reason.
- A start that changes the mode, the provider or credential identity lifts a standing
  refusal in one transaction, Fleet included, and a refusal does not come back when you
  return to the earlier mode; a waiting cadence fault lifts nothing. A resident vehicle
  action is refused while a refusal for the configured mode stands. A Fleet token refresh
  with an unknown outcome no longer stops the service from starting: it runs as a stopped
  collector until the credentials are reconnected.
- Removed the `write-back charge-cost` command. Hub never writes to the source
  database; migration stays read-only.
- Address lookup is off in every build until you turn it on, and there is no default
  provider: `enabled = true` in `[geocoder]` without an `endpoint` is refused. The Mac
  app offers the public OpenStreetMap Nominatim service. Requests start at most once every 15 seconds to the public host and at most once a
  second to any other endpoint, also across restarts. After a 403 or 429 the Hub
  pauses lookups to that endpoint for 1 minute, doubling per refusal up to 24 hours
  (longer when `Retry-After` asks, at most 24 hours), keeps the pause across restarts,
  leaves pending address jobs untouched meanwhile and shows it as `collector.geocoder`
  in `doctor`. A lookup is `GET <endpoint>/reverse` with six parameters at building
  level (`zoom=18`).

## 2026.36.1 — 2026-09-05

- Redesigned the macOS AppKit interface, native windows, keyboard navigation,
  migration SSH selection, and animations.
- Hardened subprocess pipe cancellation and streaming outage retries while
  preserving vehicle sleep state.
- Prevented macOS supervisor restart storms for missing or unsafe configuration.
- Bounded migration completion with fresh collector readiness and rollback.
- Adopted calendar versions across source, app, and packages.
- Prepared an Apple-silicon macOS installer and Debian 13 ARM64/amd64 core-only
  packages. Debian packages omit Fleet companions; no live Tesla or restored
  backup acceptance is claimed. See [release notes](release-notes-2026.36.1.md)
  and the published build record for distribution and verification details.

## 1.0.0 — 2026-08-31

First stable source release. The immutable source boundary is the annotated
`v1.0.0` tag. No GitHub Release or release assets are published.

### Added

- a determinate progress flow for read-only TeslaMate 4.2.0+ migration;
- a combined macOS product installer containing the app and service;
- import phase diagnostics and bounded service-transition diagnostics.

### Changed

- requires a trusted OpenSSH known-host entry before guided TeslaMate migration
  sends SSH authentication or reads TeslaMate database credentials;
- requires TeslaMate 4.2.0 or newer for guided migration;
- substantially reduces repeated serialization and database lookups during
  large imports and repeat imports;
- preserves existing Hub credentials during repeat imports;
- installs the macOS app and service together from `TeslatlasHub.pkg`;
- retains the existing `v1.0.0-beta.1` tag as history.

### Fixed

- service start, stop, restart, dashboard refresh, and import completion races;
- false dashboard attention state while the service is starting;
- shutdown ownership for streaming, listeners, tunnels, and companion tasks;
- macOS application-data deletion on systems without `/usr/bin/test`.

## 1.0.0-beta.1 — 2026-08-30

Historical beta source tag.

### Added

- multi-vehicle collection, state, sync, and explicit vehicle selection;
- Fleet API onboarding, token rotation, Fleet Telemetry push, and signed
  command-proxy integration;
- Debian 13 packages and hardened systemd units for amd64 and ARM64;
- guided read-only TeslaMate 4.1.1 migration and bounded charge-cost write-back;
- data-only backup, immutable verification, restore, and separately encrypted
  credential recovery;
- native macOS diagnostics, bounded redacted logs, service controls, and
  uninstall flow;
- release evidence, SBOM, dependency notices, provenance, packaging, and
  exact-version admission gates;
- a macOS release-key vault helper for a detached AES-256 encrypted APFS vault.

### Changed

- macOS minimum version is 13 and the release is Apple-silicon only;
- collection and service shutdown now cancel streaming, listeners, active
  connections, and supervised companions with a bounded grace period;
- Debian Hub and companion units now recover through direct bounded restarts,
  stop every companion after restart exhaustion, and still permit standalone
  command-proxy enrolment while Hub is stopped;
- terrain and geocoding are disabled by default; geocoding has no implicit
  public provider and requires an operator-selected HTTPS endpoint;
- Hub is a complete new-install collector and no longer depends on TeslaMate at
  runtime;
- licence expression is `AGPL-3.0-only` for this release line.

### Beta limits

- storage, sync, authentication, and operational interfaces may change before
  v1.0.0;
- Fleet Telemetry contains selected pushed fields and is not identical to a
  complete `vehicle_data` response;
- TeslaFi import, Grafana, MQTT, App Store distribution, Intel macOS, and Linux
  distributions other than Debian 13 are not included.

## 1.0.0-alpha.1 — 2026-08-16

- Apple-silicon macOS alpha with one vehicle, legacy credentials, Owner API
  polling, Tesla streaming, local persistence, AppKit control, and read-only
  TeslaMate history import.
- No Fleet API, Fleet Telemetry, Linux package, or multi-vehicle operation.
