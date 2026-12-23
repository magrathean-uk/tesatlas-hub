# How Hub gets data from your car

## The short version

For [history-only use](install-debian.md#configure-history-only-mode), keep
your existing recorder running. Hub reads the database without a vehicle
login. For independent recording, choose a data source and a collection mode.

| Source | What Hub reads | What you need |
| --- | --- | --- |
| Legacy (default) | Tesla Owner API and legacy stream | A Hub sign-in or a controlled handover from a stopped recorder |
| Provider | Nothing yet | Not usable in this version, which cannot store another service's credentials |
| Direct Fleet polling | Snapshots from the Fleet API | Your own registered application and consent to polling costs |

[Collector settings](configuration.md#collector-mode) select the source.
The default mode permits collection inside an open
[collection window](../operations/collection-windows.md). On Linux,
[always-on collection](../operations/collection-windows.md#always-on-collection-linux)
can run from service start without a window. The Mac Hub uses windows.

## Path 1: Legacy (Tesla Owner API)

The Hub reads state and can use the legacy stream during a drive. A stream
interruption or a delayed first reading can leave gaps. Check for fresh
observations when the car is active and verify the completed trip.

For a new installation, sign in through the Hub app in an open window, or
follow [Debian collection setup](install-debian.md#collection-mode-account-tokens).
Hub exchanges an authorisation code and stores its own login. It accepts
neither a Tesla password nor a pasted token pair.

### Guided migration on the Mac Hub

**Migrating from the source application.** Use Import History instead of a new sign-in.
The app can find a deployment that is already stopped. Stop its application
containers and disconnect its dashboards and other database clients, leaving
PostgreSQL running. Disable automatic restart and keep the application stopped;
closing its web page or pausing collection is insufficient.
Guided import reads the source application's own database user and password from
its container and uses that same pair to identify the car and read the history;
it does not ask for a separate read-only account. The import itself only reads.
The history import sets up the selected car first. With no car, take-over
refuses with `history_import_required` and asks you to import history first.
Hub then takes over its stored Tesla login using the encryption key
you paste once. Hub stores the pair encrypted and becomes its only refresher.
It discards the key and leaves the source database untouched. Take-over sends nothing
to Tesla. The car is already set up. The first refresh waits for a collection
window, without a new sign-in. Repeating take-over for the same login reports
`already_taken_over` and writes nothing. A different login in the slot is refused.
After an app restart or a dropped connection, take-over resumes without another
import. Reconnect and pass the stop check again; a server sign-in password is
asked for again and is not kept.

If take-over fails or you decline it, **Sign in with Tesla Instead** opens the
ordinary sign-in route. Hub starts with collection off and waits for sign-in
inside an open window, then collects without a restart.

The app's `none_sent` status says the source login is untouched until the first
refresh. Sign out in Hub before returning to the source. `attempt_recorded`
means a refresh may have started. Keep the source stopped until the outcome
is known and use a new sign-in if returning there. `completed` says Hub holds the
login. Treat the source copy as unusable. `sign_in_required` asks for a new
Hub sign-in and says returning to the source also needs a new sign-in. Sign out
in Hub before returning to the source in either of those last two states. See the
[migration guide](../releases/migration.md) for key errors, retries and how to
go back before or after the first refresh.

## Path 2: Provider (Owner-API-compatible service)

Provider mode uses `provider = "legacy"` with an `owner_api_base_url`
outside Tesla's Owner API origins. It needs a compatible service and a
separate [token endpoint](configuration.md#sign-in-endpoint-and-region)
under `[collector.legacy_auth]`. This version has no way to enter or store a
provider's token, so Provider mode collects nothing yet.

A Tesla login is never sent to a provider. With an address outside Tesla's
origins, Hub refuses a new Tesla sign-in and the take-over of a source login
(`provider_mode_sign_in_unavailable`) before anything is sent. If a Tesla login
is already stored, Hub keeps it, sends nothing and reports
`collector_auth_configuration_error`. To collect with that login, set
`owner_api_base_url` back to Tesla's address, or remove it, and restart Hub.

## Path 3: Direct Fleet polling (your own Tesla developer application)

**How it works.** Direct Fleet uses polling with your own Tesla developer
application. Tesatlas does not supply a shared application or relay. Polling
needs no inbound connection to Hub; the public key file is hosted on a domain
you control. It has its own sign-in path, the `setup-fleet` command.

**What you need.** A Tesla developer application (client ID, client secret and
one registered redirect URI), a domain that serves the Hub-made public key file,
and a payment method with a billing limit on the developer account.

**Steps.** The Mac app does not offer Fleet, on a new installation or later. On
Linux, set Fleet up with the `setup-fleet` command: its steps save the public
key, register your domain, sign you in with Tesla, find the vehicles and start
polling. `setup-fleet --help` lists them. No token is ever pasted. After you
approve the sign-in, Tesla sends the browser to your redirect URI with a `code`
and a `state`. Copy both from that one address: Hub sends the code to Tesla only
when the state is the one this sign-in began with, so a code from someone else's
sign-in is refused (`sign_in_state_mismatch`). A trip between polls may leave no
sample.
The Legacy migration procedure does not register a Fleet application.

## Path 4: Self-hosted Fleet Telemetry (not offered)

Hub refuses telemetry receiver configuration and Fleet command proxy settings.
Do not open an inbound port for them. See [Fleet polling only](configuration.md#fleet-polling-only).

## Switching paths

Keep one owner of the login. Before a change, back up the history, record
open sessions and prevent automatic restarts of the retiring collector.
A claim on one host cannot enforce ownership on another.

For a window, follow [Roll back to the other logger](../operations/collection-windows.md#roll-back-to-the-other-logger).
For [always-on Linux](../operations/collection-windows.md#always-on-collection-linux),
follow the service stop and handback procedure there. Closing a window does
not stop an always-on recorder. Check for a pending refresh before returning
to the previous logger. It may need a fresh sign-in. Confirm the first new
observation, then reconcile the sessions on both sides of the switch.
Restarting a service cannot recreate readings that neither logger received.

## Privacy summary

Hub stores history locally. The selected provider handles the requests
you send it. [Address lookup](configuration.md#geocoding-and-terrain) is
off by default. Enabling it sends positions to the endpoint you configure.
