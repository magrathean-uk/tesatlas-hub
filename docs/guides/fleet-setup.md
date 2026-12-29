# Fleet API setup

The Mac app does not offer Fleet yet: its setup shows only the owner sign-in.
On Linux, use the `setup-fleet` command. Its steps are `public-key`, `register`,
`figures`, `begin`, then `setup-fleet` without a step to exchange the code from
the Tesla page and find your cars, then `activate`. Use `discover` to repeat
discovery with the stored sign-in. See `tesatlas-hub setup-fleet --help`.
Check that you can run this command before you create an
application or prepare a domain. Where the steps below name pages and buttons,
they describe the app's Fleet pages, which are switched off in this release.

This guide covers direct Fleet polling with your own Tesla developer
application. The app's pages follow this order: prerequisites, public key file,
registration, consent, sign-in and a final page that shows your car and starts
collection. Fleet is a second choice beside the Owner sign-in, which stays the
default. The [collection paths guide](collection-paths.md) compares all paths.

Fleet in this release is **polling only**. Hub asks Tesla for vehicle data at
an interval; it does not configure Fleet Telemetry push, runs no receiver and
needs no inbound connection. It sends no vehicle command (Hub never does, on
any provider). Hub runs no relay and Tesatlas supplies no shared application:
the application, its client secret and its bill are yours.

On a new Linux Hub that supports collection, set `provider = "fleet"`
in `[collector]`. Leave `interval_seconds = 0` until you accept the cost of
polling. A positive interval can allow billed reads as soon as the Hub
has a login, a configured car and permission to collect. Start or restart
the service with these settings.

Check `collectionMode` and `phase` in `window status`. Registration, sign-in
and discovery need `phase` to be `open`. In the default `windows` mode, this
requires a [collection window](../operations/collection-windows.md).

On Linux with [always-on collection](../operations/collection-windows.md#always-on-collection-linux),
the phase can be `open` without a grant. The service refuses `window close`
in this mode. Once you enable polling, billed reads can continue while the
service runs.

## What you need

- A Tesla Developer application with the `authorization-code` grant, the
  `Vehicle Information` and `Vehicle Location` scopes, a client ID, a client
  secret and one registered redirect URI. Create it at
  <https://developer.tesla.com/dashboard>, or
  <https://developer.tesla.cn/dashboard> for China, with a Tesla account that
  has a verified email address and multi-factor authentication.
- A domain you control, able to serve one static file over HTTPS (step 2).
  Nothing connects to your Hub.
- A payment method and a billing limit on the developer account. Tesla bills
  the vehicle data reads that polling makes.
- The Tesla account region: North America and Asia-Pacific, Europe, Middle East
  and Africa, or China. Choose the account's region, not the car's present
  location. China uses a separate Tesla.cn account and application.

Hub stores the client ID, region and the tokens it obtains. It uses your client
secret for the registration and the sign-in exchange only, and never stores it.
Tokens are never typed in or pasted: the Hub app and the service exchange the
authorisation code themselves.

## 1. Enter the application details

The Mac app does not show its Fleet pages in this release, on a new installation
either. On Linux, give the same details to the `setup-fleet` steps; their `--help`
names each one. Where the pages are switched on, the first lists these
prerequisites as a checklist, then asks for the client ID, the client secret (a
hidden field), the region, the redirect URI and your domain.

The redirect URI must be exactly the address registered on your application.
The Hub app's sign-in window cancels that navigation before it loads, so no
page needs to exist at that address, and the authorisation code never reaches a
web server.

## 2. Save and publish the public key

Choose **Save public key** and pick a folder outside Hub's data folder and
configuration folder. Hub creates its Fleet key on first use, keeps a copy of
the public key in its own secrets folder (never in a backup) and writes the same
public key to the file you chose. The private half would only sign vehicle
commands, which Hub never sends, so Hub does not keep it.

An earlier version kept the private half in `secrets/fleet-command-key.pem`.
Hub removes it there when you next save the public key, register or sign out.
The public key stays the same, so nothing has to be published or registered
again.

Publish that file on your domain at exactly:

```text
https://YOUR-DOMAIN/.well-known/appspecific/com.tesla.3p.public-key.pem
```

## 3. Register the application

When the phase is `open`, choose **Register**. Hub gets a Tesla partner
token with your client ID and secret, registers your domain, then reads back the
key Tesla holds for it. Registration succeeds only when Tesla returns your
domain and the key that Hub made. If Tesla holds a different key, or cannot
fetch one, Hub says so; fix the published file and register again.

## 4. Accept the cost

On Linux, run `setup-fleet figures` to see the configured polling intervals,
the monthly cap and the prices built into the Hub. This command works
without the service. It does not record consent or turn on polling.
Continue only if you accept the cost.

Hub enforces its own monthly cap on scheduled polling. The default is 1000
cents (10 US dollars). Scheduled polling stops at the cap.
Tesla's current rate is the source of truth for the bill: check the developer
dashboard and keep your own billing limit set there too.

## 5. Sign in with Tesla

When the phase is `open`, choose **Sign in with Tesla**. Hub starts one attempt,
valid for 10 minutes, and the app opens Tesla's authorisation page in its own
window. Approve both scopes: vehicle information and vehicle location. The app
checks the returned `state`, then hands the code to the service, which exchanges
it and stores the login. The service checks the `state` again before it sends the
code. With the `setup-fleet` command, copy the `code` and the `state` from the
address Tesla redirects your browser to, and pass both with the `binding` that
`setup-fleet begin` printed. A code without this sign-in's `state` is refused
and not sent. A grant that lacks either scope is refused and nothing
is stored; sign in again and allow both.

The sign-in lists your cars; Tesla does not bill that list. The consent still
comes first, because the polling that follows is billed. If the list fails after
the login is stored, the app offers to retry the discovery without signing in again.

## 6. Choose the car and start

The last page shows your car and starts collection. If your account has several
cars, choose one.

On Linux, `setup-fleet activate` requires a stored sign-in and a configured
car. It changes `interval_seconds` from 0 to 300 and keeps any positive value.
The [Fleet polling settings](configuration.md#fleet-polling-cadence-cost-and-cap)
control how often the Hub reads vehicle data.

The Debian package and the container may not change
their configuration file; there the command names the line to add
(`interval_seconds = 300` in `[collector]`) and the restart that starts
collection.

If the service restarts during sign-in, check `status` first. If the Hub
stored the login, use `setup-fleet discover` to find the cars again. If it
did not, start a new attempt with `setup-fleet begin` and obtain a new code.
Never send the old code again.

## Check it

```sh
tesatlas-hub --config /absolute/path/config.toml status
tesatlas-hub --config /absolute/path/config.toml doctor
```

Check that `status` shows `provider` as `fleet` and `fleetCredentials.present`
as `true`. It can warn that you are near the cap or have reached it.
It does not show a request count.
During collection, check that `latestObservedAtMs` advances in the car's
entry under `vehicles` while the car is in use.

## Not offered

- **Telemetry push.** A configuration with `[collector.fleet_telemetry]` does
  not load, and `configure-fleet-telemetry` is refused.
- **Vehicle commands and the command proxy.** Fleet configuration keys for a
  command proxy do not load, and every vehicle action is refused with
  `vehicle_commands_not_offered`.
- **Stored tokens from elsewhere.** Hub refuses a Fleet login it did not
  obtain itself, and any input with a token-named key. Fleet rows from an
  earlier version are never admitted; sign in again.

## Revoke access

Revoke the application from Tesla Account Security, then sign Hub out
(`tesatlas-hub control sign-out`) to remove its stored credentials locally. With
the Debian package, stop the service first and run the command as the service
account; see
[Sign out, or rotate the credential key](install-debian.md#sign-out-or-rotate-the-credential-key).
The public key stays in Hub's secrets folder, because your domain still names it;
it gives no access to a car.

Official references:

- <https://developer.tesla.com/docs/fleet-api/getting-started/what-is-fleet-api>
- <https://developer.tesla.com/docs/fleet-api/getting-started/regions-countries>
- <https://developer.tesla.com/docs/fleet-api/authentication/third-party-tokens>
- <https://developer.tesla.com/docs/fleet-api/authentication/overview>
