# Error reporting (opt-in)

The Hub sends nothing to anyone by default. A stock build, the Debian package, the container image and the Mac app contain no reporting client.

For your own diagnostics you can build the Hub with the `sentry` cargo feature and point it at a Sentry project you own:

```sh
cargo build --release --locked --features sentry
TESATLAS_HUB_SENTRY_DSN='https://<key>@<host>/<project>' tesatlas-hub serve
```

Both steps are needed. Without the feature the variable is ignored; with the feature but no variable nothing is sent. `TESATLAS_HUB_SENTRY_ENVIRONMENT` names the environment (default `self-hosted`).

## What is sent

- Errors, panics and traces (all of them, no sampling).
- Cron Monitor check-ins: `history-refresh` (each refresh run, expected every 30 minutes) and `hub-heartbeat` (every 5 minutes while the Hub is serving). A missed `hub-heartbeat` is the signal an uptime monitor can alert on.

The TypeScript SDK and the Home Assistant integration contain no reporting code and send nothing.

## What is removed first

Before anything leaves the process the Hub strips IP addresses, tokens and bearer headers, request and form data, user names, stack variables and source context, and anything that looks like a coordinate, position or address. In text, URLs lose their user info, host and query values, and the values of `password: x`, `token=x` and JSON or Debug-style pairs are removed. Every event and trace carries the fixed host name `hub`, never the machine name. Trace spans pass through the same cleaning as events (it runs in the transport, because traces do not go through the event filter). It sets no user and attaches no session replay or profiling.

Keep the DSN in a secret store and pass it through the service environment (for systemd, an `EnvironmentFile=`); never put it in the config file or the repository.
