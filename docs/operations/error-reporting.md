# Error reporting (opt-in)

The Hub sends nothing to anyone by default. A stock build, the Debian package, the container image and the Mac app contain no reporting client.

For your own diagnostics you can build the Hub with the `sentry` cargo feature and point it at a Sentry project you own:

```sh
cargo build --release --locked --features sentry
TESATLAS_HUB_SENTRY_DSN='https://<key>@<host>/<project>' tesatlas-hub serve
```

Both steps are needed. Without the feature the variable is ignored; with the feature but no variable nothing is sent. `TESATLAS_HUB_SENTRY_ENVIRONMENT` names the environment (default `self-hosted`).

A build with the feature says once at the start of `serve` whether reporting works: `error reporting is active`, or a warning that the address in the variable is not valid. The address itself is never logged. Check this line after a change: a monitor that has never received a check-in cannot tell you that the Hub stopped.

Panic reports take their function names from the symbol table that `cargo build` leaves in the program. `scripts/build-deb.sh` and the `Dockerfile` strip the copy they package, also when you build it with this feature, so its panic reports can lack function names. To get them, run the program that `cargo build` made.

## What is sent

- Errors and panics (all of them, no sampling). No traces, spans or performance data.
- Cron Monitor check-ins: `history-refresh` (each full comparison, expected every `integrity_sweep_minutes`, 6 hours by default) and `hub-heartbeat` (every 5 minutes while the Hub is serving). A missed `hub-heartbeat` is the signal an uptime monitor can alert on.

The TypeScript SDK and the Home Assistant integration contain no reporting code and send nothing.

## What is removed first

No free text from the Hub leaves the process. Every event is rebuilt with a fixed shape from the Hub's own record of it, not filtered from what the reporting library assembled, and anything without such a record (a direct library call, a trace) is dropped; no operating system, runtime or other context, tag or field outside the list below is sent. An error event or a breadcrumb carries its level, its time and where in the code it was logged (module and line), never its message or error text. Of its fields only numbers and booleans under exactly a known diagnostic name (codes, timings, attempt and pack counts) are sent, plus text that is exactly one of a fixed list of diagnostic codes; host names, ports, database names, paths, car selection, row counts and vehicle ids are dropped, not scrubbed. A panic is reported by type and stack (function, module, file name and line of each frame), without its message. Request data, user names, stack variables and source context are removed, and every event carries the fixed host name `hub`, never the machine name. The transport sends only the event that rebuild produced. It sets no user and attaches no session replay or profiling.

Keep the DSN in a secret store and pass it through the service environment (for systemd, an `EnvironmentFile=`); never put it in the config file or the repository.
