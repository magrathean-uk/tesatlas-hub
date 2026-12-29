# Troubleshooting

Start with the message shown by Hub. Preserve your data and configuration;
uninstalling, deleting a database or repeatedly reconnecting an account is not
a first diagnostic step. Review logs before sharing them.

## Setup passes but new data is missing

Confirm that the service is running, the expected vehicle is configured and
diagnostics are current. Check logs for authentication, connectivity or provider
errors. An asleep vehicle or a vehicle without connectivity may legitimately
have no new samples. Do not wake it merely to prove that collection works.
Imported history is not evidence of fresh collection. See
[Driving data stops](#driving-data-stops) before changing credentials.

## Hub will not start

Run the read-only checks first:

```sh
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml doctor
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml preflight
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml status
```

Those are Debian package commands. For Docker or a source checkout, see
[CLI reference](cli.md#platform-invocation).

Check absolute paths, private-file ownership and mode, loopback/TLS binding,
database admission, and whether another Hub process holds the user lock.

## Driving data stops

Check vehicle connectivity before changing Hub. A car without cellular or Wi-Fi
signal cannot deliver live data. Legacy streaming reconnects with bounded
recovery. A genuine no-signal interval may remain a route gap.

Confirm only one service owns the provider token pair. Never run the source application and
Hub concurrently with the same legacy refresh token.

## Service stopped but a port looks open

Check the owning process instead of assuming it is Hub:

```sh
sudo lsof -nP -iTCP:8080 -sTCP:LISTEN
sudo /usr/bin/tesatlas-hub service status
```

The second command is for Debian. With Docker, use `docker compose ps` for the
service state.

A normal Hub stop closes collection, streaming, active connections
after the bounded grace period, and the listener.

## Source application import fails

Run `source-check`. The running app must be the source application at a supported release, and
Hub admits only an exact recognised schema set. A newer or
modified schema is rejected rather than guessed.
Passwords must not appear in the PostgreSQL URL.

## Diagnostic sharing

Use bounded journald output on Debian or `docker compose logs --tail 100` with
Docker. Review them before sharing. Do not publish tokens, pairing payloads, VINs, coordinates,
private addresses, production databases, or immutable packs.

For reproducible non-security defects, use the GitHub bug template. Report
vulnerabilities privately under the [security policy](../../.github/SECURITY.md).
