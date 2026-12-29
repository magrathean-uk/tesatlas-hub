# Collection windows

Hub sends Tesla traffic only on the host a signed grant names and only while
a collection window is open. A Linux Hub can instead collect continuously with
no window; see [Always-on collection (Linux)](#always-on-collection-linux). Its login comes from a Hub sign-in or a migration
from the source application: it must be stopped before take-over and stay stopped,
and the Hub becomes the only program that refreshes that login. Outside a
window Hub sends nothing to Tesla (no sign-in exchange, vehicle discovery,
vehicle read or token refresh).

The separate `take-over-source-token` step reads the source database
read-only, with the source application stopped, and stores the login locally, without contacting Tesla. Run it with
the Hub service stopped, the window Closed and its handback recorded. The
first refresh waits for the next collection window. The history import must
run first and sets up the selected car; with no car, take-over refuses with
`history_import_required` and asks for the import first. No later car discovery
or new sign-in is needed for take-over. Follow the
[migration guide](../releases/migration.md) for the key, retries and returning
to the source application. After take-over, leave the source application stopped between windows too.
History-only imports remain read-only and do not read credentials.

This guide covers issuing a grant, trusting the issuer, issuer key custody,
opening, stopping, rolling back, restarting and removing refused credentials. `tesatlas-hub window --help`
lists the verbs.

`window status`, `window trust`, `window open`, `window close`, `setup`, the
credential-recovery commands, `purge-refused-credentials`, `backup-now`,
`backup-result` and `backup-status` are forwarded to
the running Hub service, which
holds the window authority. With no service running they are refused with
`service_not_running` before they read any file, standard input or the
network. The issuer verbs (`window issuer-init`, `window issuer-trust`,
`window issue`, `window void`) and `window host-id` run on the issuer Mac
without a service.

## Migration and first refresh

The app discovers a source deployment that is already stopped. Its application
containers must not be running, dashboards and other database clients must be
disconnected, and automatic restart must not bring them back. Keep PostgreSQL
running. Closing a web page or pausing collection does not stop the application.
Keep the source stopped for as long as Hub owns that login.

A repeat take-over for the same login reports `already_taken_over` and writes
nothing; a different login in the slot is refused. After an app restart or a
lost connection, setup resumes take-over without importing again. Reconnect
and repeat the stop check; a server sign-in password is asked for again and
is not kept.

If take-over fails or is declined, **Sign in with Tesla Instead** starts the
ordinary sign-in route. With the imported car and no login, Hub runs with
collection off until sign-in inside an open window, then collects without a
restart.

The app distinguishes four refresh states. `none_sent` means the source login
is untouched and the first refresh waits for a window; sign out in Hub before
returning to the source. `attempt_recorded` means a refresh is in progress:
keep the source stopped until its outcome is known, and use a new sign-in if
returning to it. `completed` means Hub holds the login; the source copy may
stop working (in testing the source application kept refreshing its own
copy). `sign_in_required` asks for a new Hub sign-in and also requires
a new sign-in if returning to the source. For either of those last two states,
sign out in Hub before restarting the source application. See the
[migration guide](../releases/migration.md#going-back-to-the-source-application).

## Always-on collection (Linux)

For continuous recording on Linux, configure both the mode and a positive
inventory interval. Apply this example only after a handover to a single
recorder. Leave collection disabled for a history-only installation. To change
a mirroring Hub into the recorder, follow
[Switch from mirroring to recording](switch-to-recording.md).

```toml
[collector]
mode = "always_on"
interval_seconds = 300
```

The interval defaults to zero, which disables polling even if the collection
window reports `open`. On macOS a first setup sets the interval when it
configures a car. On Linux the sign-in never sets it: set it yourself and
restart the service. Until then, `setup complete` reports
`"collectionCode": "collection_interval_unavailable"`. Check the saved
configuration after a restore or upgrade. The 300 seconds
govern the vehicle list when no state check is due. [Vehicle data uses separate
intervals](../guides/configuration.md). While every car sleeps, the Hub
checks the shared vehicle list every 30 seconds (`sleeping_poll_seconds`).
An entire short trip can fit between two checks. While online in the idle
window and while charging, a direct Owner login defaults to a full read
every ten seconds.
During an active fast charge with positive power the next read is due in
five seconds. Set `charging_poll_seconds = 10` to keep all chargers on
the ten-second interval. `online_poll_seconds` controls idle reads
independently. An interruption entirely between reads may be invisible
even when the stream is healthy.

During a drive with a healthy stream, the direct Owner recorder refreshes
temperature and tyre pressure every 15 seconds by default. To keep the
previous one-minute interval after an upgrade, set
`driving_stream_poll_seconds = 60`. The stream still supplies positions.
The ten-second fallback interval for a lost stream stays the same.

After the vehicle list reports a car awake, a full read can catch a charge
even when the parked stream shows zero power. For a direct Owner login in
always-on mode a confirmed drive or charge clears the previous idle wake
limit for that car. A new sleep and wake can then trigger another read.
After an idle response, a new sleep cycle also qualifies when the car is
reported asleep again at least one state-check interval after the first
asleep report. This uses the longer of the suspended and sleeping
intervals (30 seconds by default). Only a subsequent online report
allows the read. A restart discards this evidence.

Brief state changes, a single asleep report or going offline still share
the idle limit. In those cases a charge with no stream signal entirely
inside the suspension interval can be missed. The Hub sends no wake
command.

Verify that the collector holds its lease and the selected car's durable
observation advances when the car is in use. A responsive service or an open
window alone cannot establish that the car is being recorded.

- The service starts the collector when it starts and restarts it after a
  failure, with a backoff that doubles from 4 seconds up to 60. Token refresh
  runs on its normal schedule. No issuer trust, grant, consumption anchor,
  owner confirmation or network time probe is used or needed.
- One collector per user: the service takes the same per-user collection
  claim a window holds (`~/.local/state/tesatlas-hub/host-claim.lock`, outside
  the data directory). A second Hub of the same user, even with another data
  directory and port, reports phase `closed`, starts no collector and sends
  nothing to Tesla, token refresh included, until the first one stops. Within
  a data directory the process lifetime lock and the collector lease apply as
  before.
- One Hub per Tesla login: the service also claims the stored login, keyed
  on the token that began it, in `logins` beside the per-user claim. Both
  live under the home the system's user database (`/etc/passwd`) gives the
  service's user, whatever `HOME` says; a user with no home listed there
  (a bare numeric uid) cannot start always-on and the service exits with an
  error that says so. The claim names the data directory that took the
  login first. Another Hub of that user with a copy of the login (two
  take-overs of the same source login, or a copied data directory) reports
  phase `closed` and sends nothing to Tesla, also after the first Hub
  stopped or crashed, for as long as the first data directory still has its
  store. A path that cannot be read keeps the claim, but an unmounted volume
  that looks empty counts as removed. The claim does not stop every used
  token from being sent again: an older copy of the data, restored in place
  or by restoring files, or started after the first store has gone, can send
  one. Before you start such a copy, sign it out while the service is stopped
  (`control sign-out`), then sign in again. To move a login
  to another data directory, stop the old Hub and remove its data directory,
  or delete its `login-*.owner` file. A fresh sign-in starts a
  login of its own and needs neither. These claims are local to a user on
  one host. Never share the refresh login across users or hosts. Before
  handing over, stop the old recorder and prevent automatic restarts,
  including after a reboot. Verify exclusive ownership before starting the
  new recorder. A backup of the old login may no longer be usable after a
  refresh. Rehearse a fresh sign-in and verify new durable observations on
  return.
- The collector only reads: the products list, the vehicle state, vehicle
  data, the legacy stream and the token refresh. No build can wake a car or
  send it a command.
- `window trust`, `window open` and `window close` are refused with
  `always_on`. `window status` reports `"collectionMode": "always_on"` with
  phase `open` (`closed` while another Hub of the user holds the claim);
  `status` and `doctor` report `collectionMode` too.
- `/readyz` answers `ready` while the collector runs and holds its lease.
  `collector_absent` then means the collector is not running (starting,
  backing off after a failure, paused for a sign-in, or held off because
  another Hub of the user collects), never that a window is closed.
- Sign-in, credential recovery and `purge-refused-credentials --confirm`
  pause the collector for their own run instead of waiting for a closed
  window. History repairs need the collector stopped, so they wait while
  always-on collection runs.
- After a drive or charge closes, the collector signals the supervisor
  once the write commits. On its next pass, normally within five seconds,
  the supervisor checks the store for completed sessions. It also checks
  about once a minute if a signal never arrives. These checks make no
  vehicle requests. Building and delivering the update takes additional time.
- The service records closed coverage separately for each car and plans
  the next update for phones using profile 1.4. A car charging overnight
  can keep its session open while another car publishes a drive. Coverage
  ends after the newest stored row of the closed sessions and before any
  session still open. A session inherited at takeover keeps its source ID.
  The recorder can resume an open session after restarting.
- For a car recorded from scratch, a change of state such as going to
  sleep can arrive after the last session closes. The service checks
  which state the signed history contains and schedules a refresh if it
  falls behind. A transition during a build remains due for the next
  pass. This check does not extend session coverage or contact the car.
- Before each collector launch the service checks the stored login claim
  again, including immediately after setup. The store must record the Hub's
  role before capture starts. If that write fails, the supervisor retries
  and the collector stays stopped. Once the store records the Hub's role,
  the source database supplies history only up to the take-over. The Hub
  refuses `migrate`, history refresh, rebuild and other imports before
  contacting the source. Its source current-position reader stays off.
  A 1.4 publication only composes heads from the history imported
  before and the Hub's own store: it never removes, replaces or merges away a
  drive, charge, position or charge sample the Hub collected, and leaves
  every row not yet recorded as coverage alone until its record. A 1.4
  publication that fails (the store busy, the build refused, its thread not
  started) runs again after a minute, then at growing intervals up to half an
  hour.
- Import and `take-over-source-token` still need the service stopped and the
  source application stopped. Import the history first, then take over, then
  start the service: an always-on Hub with no login yet does not record, so
  the store stays importable until the take-over. After a take-over the
  report reads `"firstRefresh": "collector_start"`: the first refresh goes
  out when the service next starts the collector.
- To resume imports, stop the service, set `mode = "windows"` or switch
  the Hub to history-only, then start it once. Check the service log for
  "always-on recording handed back". The Hub keeps its own rows, including
  observations outside closed coverage. At successful handback, the Hub
  seals each car's history through its newest eligible row. The next
  always-on period starts when collection resumes. Rows imported from
  the source in between stay in place.
- If `serve` reports `recorder handback failed`, it exits before opening
  the listener or starting a source refresh. Keep automatic restarts off.
  Check the catalogue error and available space. Correct the fault and
  retry the same handback. Verify each car's last drive and charge, including
  any open or deferred sessions. Check that the Hub has stopped collecting
  before giving the source application sole control of the login. Check
  that application for new durable observations after it starts.
- macOS refuses `mode = "always_on"` when it loads the configuration, and an
  always-on controller built on macOS never opens its gate; the Mac Hub keeps
  collection windows.

To change modes, stop the service and update the configuration. Recheck the
recorder handover before starting it again. Removing the mode key (or setting
`mode = "windows"`) returns to the window model.

## How a window works

- A *grant* is a small signed file naming one host, a start, a hard expiry, the
  approver (exactly the owner) and a reason. The issuer signs the canonical
  body; Hub verifies the signature, the approver, its own host, the sequence
  number against its consumption anchor and the length against the code ceiling
  (four hours). A grant cannot be extended; a longer window needs a new grant.
- States: Closed, Pending (before the start time), Open, Closing, Closed.
  Close reasons are `expired`, `operator_close`, `clock_invalid`, `reboot`,
  `state_unverifiable` and `claim_lost`. `relogin_needed` and `owner_api_refused`
  are reserved: nothing closes a window with them.
- Inside a window the service's supervisor starts the collector, restarts it
  with backoff after a failure (the gap is recorded) and stops it at the hard
  expiry without an operator. The local API keeps serving throughout.
- Only one collector holds a window at a time: the process lifetime lock, the
  collector lease and a per-host claim all apply, and the issuer refuses
  overlapping grants for any host, with a gap of at least 15 minutes between
  hosts.
- Hub checks its clock against an NTP server when you request a window and
  every five minutes while it is Pending or Open. A measured offset of more
  than 30 seconds in either direction refuses the open with `clock_offset`,
  or closes an active window with `clock_invalid`. After a missed probe, Hub retries after 30 seconds. It
  closes on the third consecutive miss, or on a miss at least five minutes
  after the first. A measurement within the limit clears the miss count.
  At service restart, Hub requires a measurement within the limit before it
  resumes a window.
- On close Hub writes a handback record: grant id, opened and closed times,
  reason, coverage (the open interval minus recorded gaps) and per-table
  high-water marks for drives, charges and positions. The same write closes a
  drive or charge still open at its last evidence: a drive ends at its last
  recorded movement and a charge at its newest sample, never at the handback.
  The session then reaches the local API, sync and the next import once, even
  if Hub never collects again. This applies at expiry, after `window close`,
  when import admission records a handback the store lacks, and when a
  restored store whose window was left open is sealed with no window open on
  this host. If that seal cannot be written when the service starts, Hub tries
  it again while no window is Pending or open, and before a Pending window
  starts, and withholds the prepared history that depends on it. Until it
  succeeds, `window open` answers `handback_pending` without using the grant,
  and a window already Pending does not start. An always-on Hub tries it only at
  its start. A window that is still open closes nothing. A local write already
  under way may finish after the handback (see the sign-in notes below); a
  session it opens is taken up when the next window opens.

## Issuer key custody

- The issuer runs on the owner's Mac only. Its Ed25519 private key lives in a
  password manager and is read at each issuance as a 0600 file passed by path. It
  is never stored in a repository, the data directory, a backup, a build machine
  or the login keychain.
- Create the key pair and the issuer ledger once with
  `tesatlas-hub window issuer-init --key-out KEY --trust-out TRUST`. Store the
  private key in a password manager, then discard the local copy. The trust
  document (the public key, its id and the trust epoch) goes to each Hub with
  `window trust`. `window issuer-trust --key-file KEY --trust-out TRUST` writes
  it again; add `--new-epoch` to start a new trust epoch.
- The ledger is a hash-chained file in a fixed private folder below the home
  folder of the issuer's account (directory mode 0700, internal drive).
  `src/collection/window/issuer.rs` defines the folder, and no option changes it.
  After each issuance the ledger head digest and sequence are pinned in the login
  keychain; a ledger that neither matches nor extends the pin refuses issuance,
  which detects a restored older ledger.
- Issuance holds one exclusive lock from the overlap check through signing and
  publication. A reservation entry is written and synced before signing; if
  publication fails, the reservation keeps blocking overlaps until it is voided
  with `window void --key-file KEY --seq N --reason TEXT`.
- The issuer refuses to write a grant if the key file is missing, unreadable,
  wider than 0600 or the wrong length; the key id differs from the ledger; the
  ledger is missing or its chain is broken; the approver is not the owner or the
  approval reference is empty; the expiry is not after the start, is already
  past or exceeds the ceiling; or the interval overlaps another grant.

## First start on a fresh Mac

On a Mac with no Hub service yet, the owner sign-in starts the service, so the
window verbs below have something to talk to:

1. Open the app. In setup choose **Get Started**, **New installation**,
   **Continue**, **Owner sign-in**, **Continue**, then **Connect Tesla**.
2. The app confirms that no Hub LaunchAgent file exists and no Hub job is
   loaded, writes the default configuration, installs and starts the Hub
   service and waits until it answers (the page shows **Setting up Hub…**).
   Nothing is sent to Tesla, nothing is imported and no account is created.
3. A Hub that was never configured (every collector path off, a loopback
   bind, no car, no credential and no imported history) starts idle: its
   start check prints `"state": "idle"`, `window status`, `window trust`,
   `window open` and `window close` answer on the local control channel, and
   the collector stays off. Any other state is checked as before, so a Hub
   that is configured but broken still refuses to start.
4. With no Open window the page shows "Hub is set up and running on this
   Mac" as a notice, not an error: the service stays running and idle, both
   Tesla sign-in actions are unavailable and the bottom button is **Done**,
   which closes set-up without touching the service. The page asks the
   service again, read-only, whenever it shows and whenever you return to the
   set-up window, so it follows the window: with a window open it is the
   ordinary page with **Connect Tesla**. A faulted window (its state needs a
   new trust document), an answer the app cannot read, a pending credential
   recovery or a service that does not answer are never shown as the healthy
   notice: each has its own line. The window's close button works once the
   service answers, also after **Back**, and closing leaves Hub running. If
   the start fails, the page shows why and the app removes the service it
   installed (only that one); press **Connect Tesla** to retry. A removal that
   fails is reported and finished by the next press.
5. Trust the issuer, issue a grant and open the window as described below.
6. Return to the set-up window (or open set-up again from the app's Tesla
   account menu): the page shows **Connect Tesla** and the Tesla sign-in page
   opens when you press it. The sign-in runs in the running service, inside
   the window; the service does not restart.
7. Once a car is configured, the sign-in sets the collection interval (300
   seconds) in the configuration and reloads the collector before it
   reports completion: the collector runs inside the Open window at once and
   stops when the window closes. After a stop or a restart the Hub passes the
   usual checks (a car and the Hub's own login) and collects only inside an
   Open window. The Hub records that it was set up in `hub-setup.json` beside
   its catalogue; a set-up Hub whose `hub.sqlite` is missing or empty refuses
   to start instead of starting as new.

## Trust the issuer on a Hub

1. Copy the issuer trust document to the Hub host.
2. With the Hub service running and the window Closed, run
   `tesatlas-hub window trust FILE`. Hub stores the key and key id in its data
   directory and starts a fresh window ledger with the document's trust epoch.
   The epoch must be newer than the one Hub last trusted; a document from
   `window issuer-trust --new-epoch` invalidates every earlier grant.

A Hub whose window state or ledger is missing, corrupt or chain-broken refuses
every open until `window trust` is run again.

A full disk or a power loss can cut the last line of a ledger short. That line
was never confirmed, so neither the Hub nor the issuer counts it as damage: the
next entry replaces it, and nothing has to be repaired by hand. If it was the
ledger's very first line, the ledger was never created. Repeat the command that
creates it: `window trust` on the Hub, or `window issuer-init` with a new
`--key-out` file on the issuer's Mac.

The first trust, and any document that the active issuer did not endorse, ask the
owner in a dialog. The dialog protects against a mistaken or foreign document. It
does not protect against a hostile program that already runs as the Hub's user:
such a program can rewrite both the stored issuer and its Keychain pin, and then
have its own document accepted without the dialog.

## Issue a grant

1. Agree the window with the owner and record the approval reference. Read the
   target Hub's host id with `tesatlas-hub window host-id` on that host.
2. On the issuer Mac, run `tesatlas-hub window issue --key-file KEY
   --host-id HOST --starts-at START --expires-at EXPIRY --approver G
   --reason TEXT --approval-ref REF --out GRANT`. Times are UTC, as RFC 3339
   (`2026-11-12T09:30:00Z`) or Unix seconds. The key file is written from
   the password manager for this run only.
3. Copy the signed grant file to the Hub host (to a guest, over SSH).

## Open

1. Confirm the state is Closed with `tesatlas-hub window status`, and that no
   import is running.
2. Run `tesatlas-hub window open --grant FILE`. A refusal
   returns a stable reason code and changes no state. Typical codes:
   `host_mismatch`, `import_running`, `collector_busy`, a clock refusal, or a
   grant at or below the consumption anchor.
3. If the grant starts in the future the window is Pending and opens at the
   start time.
4. Sign in with the Hub app while `window status` reports Open. The app passes
   the authorisation code, its PKCE verifier and the redirect URI to
   `tesatlas-hub setup` on standard input; `setup` forwards them to the
   running service, which performs the exchange and vehicle discovery. Outside
   an Open window the service refuses with `window_closed`. Collection starts
   once Hub holds its own login. Confirm the latest observation advances.

   Fleet polling with your own application uses the same window: its
   registration, sign-in and car discovery each need the window Open and are
   refused with `window_closed` otherwise. Polling then runs inside the window
   only and stops at its deadline. See the [Fleet guide](../guides/fleet-setup.md).

   The exchange uses Tesla's standard public owner client, the same values the
   app's sign-in window sends: client `ownerapi`, redirect
   `tesla://auth/callback`, scope `openid email offline_access`, and the global
   owner token endpoint `https://auth.tesla.com/oauth2/v3/token`. The refresh
   of the Hub's own pair uses the same client, under the one refresh fence.
   Both requests go over HTTP/2 and TLS 1.3 only (see
   [Sign-in endpoint and region](../guides/configuration.md#sign-in-endpoint-and-region)).
   The service checks the material before anything is sent: any other
   redirect, a malformed verifier or code (`sign_in_material_invalid`) and a
   code it has already tried (`sign_in_code_reused`) are refused locally. It
   then asks the egress gate, sends one request and stores only a complete,
   valid answer, as the Hub's own login (origin `hub_login`). If the Hub's
   database is busy, locked or full, or a write fails on the disk, the Hub
   tries to store that answer up to three times, a second apart, without asking
   Tesla again. A failed sync of the key file is not tried again: the Hub then
   writes no further credential until it restarts. An expired sign-in, and any
   other refusal that is not a storage fault, is not tried again either. An
   issuer refusal (`sign_in_refused`) or an unusable or oversized answer
   (`sign_in_answer_invalid`) stores nothing; start the sign-in again for a new
   code. If no connection to the issuer was made (`sign_in_unavailable`),
   nothing was sent and the same code may be tried again. Refusals name a
   fixed code only, never the code, verifier or a token.

   Vehicle discovery follows in the same request, inside the same Open window,
   with the pair just stored: one bounded products list over the Owner API,
   through the egress gate with a permit of its own, and no vehicle-data read,
   wake or command. `setup --vehicle-id ID` configures that listed car,
   `setup --all-vehicles` every listed car, and plain `setup` the one listed
   car (or the car this Hub already holds). The configured cars let collection
   start when the collector restarts. The report then reads
   `"vehicleDiscovery": "configured"` with `"vehiclesConfigured"`, and names
   no VIN, car name or token. If discovery fails after the sign-in is stored,
   `setup` still reports `"status": "signed_in"`, with
   `"vehicleDiscovery": "failed"` and a fixed `discoveryCode`: for example
   `discovery_vehicle_not_listed`, `discovery_selection_required`,
   `discovery_answer_invalid`, `discovery_refused` or `window_closed`. The
   stored login stays and no car is configured. To finish, run the same
   `setup` again with the same sign-in material (and a corrected choice)
   within 10 minutes, before the service restarts and while that login is
   still stored: the service recognises the sign-in it stored, sends nothing
   to Tesla's token endpoint (`"signIn": "resumed"`) and only lists the cars
   again. After that, a new sign-in is needed. These `setup` instructions
   describe Legacy Owner sign-in, the only sign-in the Mac app offers. Fleet is
   set up with the `setup-fleet` command; see the
   [Fleet guide](../guides/fleet-setup.md).
   This Legacy login is only sent to Tesla's Owner API: an
   `owner_api_base_url` naming another host is refused
   (`discovery_settings_invalid`).

   While the window's collector runs it holds the Hub's credential store, so
   `setup` first asks the service to stop it; collection pauses for the sign-in
   and restarts on the new login once it ends. If the collector does not stop
   within 30 seconds the sign-in is refused (`collector_still_running`); a
   second sign-in while one runs is refused (`sign_in_busy`). A refusal before
   the write leaves the stored login as it was. If the disk does not confirm
   the write, `setup` reports `sign_in_stored_unconfirmed`: check
   `tesatlas-hub status` before signing in again. A stored sign-in whose
   follow-up cleanup failed reports `"aftercare": "pending"`; the service
   finishes it when it next opens the credential store, as the collector's
   restart does. A window closed during a sign-in stays Closing while the
   sign-in may still finish. The supervisor checks two thresholds, 40 and 55
   seconds after the window began closing, and acts on the first pass at or
   after each. It polls, and its passes are not timed to those moments, so a
   pass can come later than the threshold; the handback also does its own I/O.
   On the first pass at or after 40 seconds, new sign-in work is refused and
   nothing new starts. On the first pass at or after 55 seconds, the window is
   handed back whatever the sign-in is doing, unless it was handed back earlier
   because nothing was exchanging or writing. No Tesla traffic follows the
   handback. A local write that had already begun and then stalls is not cut
   off: it may still finish after the handback. It sends nothing to Tesla, and
   lands whole or not at all. The
   `setup` reply waits for that write, so it can arrive after the window has
   closed and report the discovery as failed. A later window, sign-in or
   credential store open picks up whatever was stored. A sign-in cut off before
   its login was committed refuses `window_closed` and leaves at most an unused
   binding, which expires; one cut off after the commit is stored with
   `"aftercare": "pending"`.

## Sign in again on a server without a screen

Use this when the Hub's Legacy (Owner API) login needs a new sign-in, for
example after a refresh answer was lost on the way, and the server has no
screen. It serves a first sign-in too. You need the server's shell and a
browser on any computer. On Debian, run the commands as `root` with the `hub`
function of the [install guide](../guides/install-debian.md); elsewhere, write
`tesatlas-hub` with your `--config`, as the account the service runs as.

1. Stop any other recorder that uses this login, and keep it stopped. Only one
   recorder may hold the Legacy login. Do this first: a Hub that already holds a
   login starts to use it as soon as step 2 switches its collection on.
2. Make sure that the Hub will record once it is signed in. The packaged
   configuration has no `[collector]` table, which leaves collection off. On a
   server that is to record continuously, add these lines to `config.toml`
   (Debian: `/etc/tesatlas-hub/config.toml`, edited as `root`), then restart the
   service (Debian: `systemctl restart tesatlas-hub.service`; Docker:
   `docker compose restart hub`):

   ```toml
   [collector]
   mode = "always_on"
   interval_seconds = 300
   ```

   A server that records in collection windows needs `interval_seconds = 300`
   without the `mode` line, and an open window: see [Open](#open), and check that
   `hub window status` reports `open`. An always-on Hub needs no window. A Hub
   that already recorded with this login has these settings.
3. Run `hub setup begin`. It prints JSON with `authorizeUrl` and `expiresAt`.
   You have 10 minutes. Running it again replaces the address, and a restart of
   the service drops it.
4. Open `authorizeUrl` in the browser and sign in to the Tesla account. Check
   in the browser that it is the right Tesla account, because a successful
   sign-in replaces the stored login.
5. The sign-in ends at an address that starts with `tesla://auth/callback`.
   Copy the whole of it. A browser on a computer normally has no program for
   `tesla://`, so it may show an error, or not show the address in its bar. In
   that case, open the browser's developer tools before you sign in, keep the
   network log, and copy the redirect address from the last request or from
   the console message about `tesla://`.
6. Run `hub setup complete`, paste the address at the prompt and press Enter.
   Nothing shows as you paste. With several cars on the account, add
   `--all-vehicles` or `--vehicle-id ID`. Do not put the address on the command
   line or in a file.
7. The report reads `"status": "signed_in"`. If it also reads
   `"collectionState": "off"`, the login is stored but nothing is recorded:
   set the interval as in step 2 and restart the service. With
   `"vehicleDiscovery": "configured"` no new sign-in is needed; with `"failed"`,
   also choose the cars as described below. Check `hub status` and that
   observations advance.

The address holds a one-time code. The Hub sends it to Tesla at most once:
once it has been sent, or may have been, run `setup begin` and sign in again,
whatever the outcome. If nothing was sent, because no connection was made
(`sign_in_unavailable`) or the window closed before the send
(`window_closed`), the Hub keeps the sign-in: run `setup complete` again with
the same address within the 10 minutes. Tesla may expire its code sooner. If the report shows
`"vehicleDiscovery": "failed"`, the login is stored; to choose the cars, do
steps 3 to 6 again with the choice.

These refusals send nothing to Tesla:

| Code | Meaning | What to do |
|---|---|---|
| `sign_in_not_begun` | No sign-in is waiting: none was begun, or the service restarted. | Start at step 3. |
| `sign_in_state_missing` | The pasted text has no `state`. | Copy the whole address and run `setup complete` again. |
| `sign_in_state_mismatch` | The address belongs to another sign-in, such as one a newer `begin` replaced. | Paste the address of the newest sign-in. |
| `sign_in_expired` | More than 10 minutes passed. | Start at step 3. |
| `sign_in_state_used` | That sign-in was already used. | Start at step 3. |
| `sign_in_material_invalid` | This is not the redirect address, or it has no usable code. | Copy the address again and run `setup complete`. |
| `window_closed` | No collection window is open. | Open one and run `setup complete` again. If that answers `sign_in_state_used` or `sign_in_not_begun`, start at step 3. |
| `sign_in_unavailable` | The Hub could not reach Tesla's sign-in service. | Check the connection and run `setup complete` again. If that answers `sign_in_state_used` or `sign_in_not_begun`, start at step 3. |

## Stop

- *At expiry:* nothing to do. At the deadline Hub stops issuing Tesla traffic,
  cancels streams, lets a token exchange already begun finish (up to 60
  seconds; a local write already under way may finish later, see the sign-in
  notes above), releases the collector lease and host claim, syncs the handback
  record and moves to Closed.
- *Early:* run `tesatlas-hub window close`. The same closing sequence
  applies with reason `operator_close`.
- Hub also closes itself on `clock_invalid`, `reboot`, `state_unverifiable` and
  `claim_lost` (at a service restart it could not take the host claim back).
- A refused Owner API does not close a window. Hub reads no car and asks for the
  car list 10 minutes after the refusal, an hour after that and then every 6 hours,
  only while a window is open; see
  [A refused Owner API](runbook.md#a-refused-owner-api). A check that fell due
  with no window open is made when the next one collects. If the first check goes
  out 4 hours or more after the refusal, the next one is 6 hours later. A signed-out account
  sends nothing until a fresh sign-in.

## Roll back to the other logger

Use this to return collection to the other logger after a window, or at any
time you want Hub to stop collecting.

1. **Stop.** Close the window (above) and confirm `window status` reports
   Closed with the handback record written.
2. **Revoke Hub's own grant.** Hub's login belongs to Hub alone, so revoking
   does not touch any other application:
   - sign Hub out (`tesatlas-hub control sign-out`) to remove its stored
     Tesla credential generations locally (with the Debian package, stop the
     service first and run it as the service account, see
     [Install on Debian](../guides/install-debian.md#sign-out-or-rotate-the-credential-key));
   - optionally revoke Hub's application from Tesla Account Security;
   - on the issuer Mac write a new-epoch trust document
     (`window issuer-trust --key-file KEY --trust-out TRUST --new-epoch`) and
     run `window trust TRUST` on the Hub, so no earlier grant can open a
     window.
   Hub's consumption anchor stays in the login keychain, so restoring an older
   data directory does not make a used grant valid again. The anchor also pins
   a close before its handback is confirmed, so restoring an Open copy cannot
   undo a completed close. If that pin cannot be saved, the close stays pending.
   When the login keychain is locked while Hub reads an anchor, macOS may ask to unlock it. For the read of an anchor saved by an earlier build, Hub waits five seconds, never stops the system helper, and treats the anchor as unavailable until a later load.
3. **Confirm the other logger resumed.** In the other logger's database, check
   that the newest position timestamp for each vehicle advances over several
   minutes while the car is driving or awake. Hub is not involved in this
   check and sends nothing to Tesla.
4. **Import the gap.** With the window Closed and the handback record written,
   run the read-only history import. Positions inside the covered interval keep
   Hub's rows; the rest come from the other logger. Import is refused while a
   window is Pending, Open or Closing.

## Restart

- Restarting the service never moves the deadline and never reopens a consumed
  grant. There is no extend command.
- If the service restarts while a window is Open or Pending, on the same boot,
  with a sound clock and before the deadline, it resumes until the original
  deadline, retakes the lease and claim, and records a `resumed` entry.
- An active snapshot whose older consumption anchor did not record whether
  the grant was open refuses resume. Trust a newer issuer trust document and
  issue a new grant; an old snapshot cannot establish that it was never closed.
- After a reboot the window closes with reason `reboot`; a new grant is needed.
- At or after the deadline it closes once with reason `expired`, timed at the
  deadline.
- If the state is unreadable it closes with `state_unverifiable`. A crash during
  Closing completes the close at the next start.
- Backups and restores never carry the window directory.
  `tesatlas-hub backup-now` runs one encrypted backup through the running
  service and `tesatlas-hub backup-status` shows the schedule; neither sends
  anything to Tesla.

## Remove refused credentials

An upgraded Hub keeps the credentials it refuses until you remove them: a
sign-in stored by an earlier version (the `pre_upgrade` origin), or other
credential material not admitted by its origin and refresh owner. A login
admitted through the source application take-over (`source_token` on `owner_api`,
refresh owner `hub`) is usable and is not refused material. Nothing is deleted
on upgrade. While such a credential is kept, `status` and `doctor` show a
`refusedCredentialPurge` entry naming the command, and while a refused
pre-upgrade credential blocks backups, `tesatlas-hub backup` is refused with
`backup_blocked_by_refused_credentials`, naming the same command. Use the
purge command to remove refused material; a new sign-in does not make that
material trusted.

1. With the Hub service running, list what would be removed:

   ```sh
   tesatlas-hub purge-refused-credentials
   ```

   The listing names each refused slot, its origin and the table that holds it,
   the old key files in the Hub's `secrets` folder and the old tables. It never
   prints a secret value, and it deletes and writes nothing.

2. Remove them:

   ```sh
   tesatlas-hub purge-refused-credentials --confirm
   ```

   The service deletes the refused rows, their encrypted values and the old
   tables in one database transaction, and removes the old key files only after
   that transaction is safely on disk. It then reclaims the freed space and
   completes the credential cleanup; the report says whether cleanup is
   complete. Admitted Hub sign-ins and taken-over logins are never touched.

The command is refused with `window_active` while a window is Pending, Open or
Closing, `collector_running` while a collector holds its lease, and
`refresh_active` while a refresh of the Hub's own sign-in is unresolved. It goes
only through the running service and makes no network connection. If cleanup
needs more free space, the report says it is incomplete, and the Hub finishes it
the next time it opens its credential store. Afterwards the store reports no refused slot and
backups are no longer blocked.
