# Security model

## Protected assets

- Hub's own Tesla access and refresh tokens;
- the window issuer key and its ledger;
- the Fleet public key Hub creates (it does not keep the private half);
- device pairing bearers and cursor-signing keys;
- exact vehicle identity, location, and travel history; and
- backup and recovery keys.

## Trust boundaries

| Boundary | Control |
|---|---|
| Local plaintext HTTP | Loopback only. The owner API checks one matching `Host` header; protected owner routes also require the private local bearer. Health, readiness and discovery require no bearer. |
| Remote sync | TLS plus paired-device bearer authentication for protected vehicle, history, sync and device routes. Health, readiness and discovery are intentionally public metadata routes. |
| Pairing | Short-lived, single-use invitation; claim is the only unauthenticated mutation. |
| Tesla credentials | Hub uses a login from its own sign-in or takes over the source application's login during migration, with the source application stopped and kept stopped. Hub becomes its only refresher. Only the resident service, inside an open collection window or with always-on collection on Linux, sends Tesla traffic and refreshes that login; one refresh runs at a time. |
| Collection window | A grant signed by the Mac's window issuer, naming this host, approved by the owner and ending at a hard expiry. Outside a window Hub sends nothing to Tesla, except with always-on collection on Linux, which uses no window or grant. History-only imports remain available; after take-over the source application stays stopped. See [Collection windows](../operations/collection-windows.md). |
| history import | Read-only PostgreSQL transaction and exact schema admission. |
| Vehicle commands and telemetry push | Not offered. Hub sends no vehicle command and takes no telemetry push; a configuration with a telemetry receiver, or a Fleet configuration with a command proxy, does not load. |
| Source release | Immutable annotated tag, exact version, clean tree, provenance classification, and licence material. |

Health, readiness and discovery remain unauthenticated on both TLS and loopback listeners. Their current response fields support health checks and the phone. The registered GET routes also support HEAD with the same public metadata headers and no body. Browser requests still pass CORS admission; an admitted preflight needs no device bearer and grants no data access. Actual protected requests require their bearer. Any later reduction of public metadata requires compatible consumer migration; the [public-field inventory](https://github.com/magrathean-uk/tesatlas-hub/issues/35) records proposals, not a change to this policy.

## Source login take-over

Take-over belongs to a migration: history imports first and sets up the car.
With no configured car, the command refuses with `history_import_required`,
tells the user to import history first and writes nothing.
History import remains credential-free. The separate `take-over-source-token`
verb reads the encrypted `access` and `refresh` values from exactly one row in
`private.tokens`. It opens its own PostgreSQL connection using the source
application's database role, with a bounded, read-only, repeatable-read
transaction, separate from the history import connection. Before reading the
row it checks for other client sessions on that database and refuses if any
exist, including dashboards. It also refuses (`source_sessions_hidden`) when the
role cannot see what another session is, because PostgreSQL hides that from a role
without the right to read all statistics. It never writes to the source database or
sends anything to Tesla. The source application's containers must not be running
or automatically restart; closing the web page or pausing collection is
insufficient. Keep PostgreSQL running and the source application stopped,
including between windows.

The verb reads the source application's `ENCRYPTION_KEY` and the database
password from standard input. The key is used in memory to decrypt the
pair, then discarded. The Hub never puts the key in a command argument,
environment variable, log line or file, and never keeps it for later use.
See the [migration guide](../releases/migration.md) for where to find it.

After decryption and token validation, the Hub seals the access and refresh
pair in its credential vault in the empty `owner_api` slot, with origin
`source_token` and refresh owner `hub`. The pair is due for refresh at the next
collection window, or, with always-on collection, when the collector starts;
take-over itself does not spend the refresh token. The
single-use rotation fence and unresolved-refresh stop still apply. The success
report contains only `status: taken_over`, `origin: source_token`,
`firstRefresh: next_window` (`collector_start` with always-on collection),
`refreshProgress: none_sent`, `sourceSessionsSeen: 0` and
`sourceNeverMutated: true`, with no token, key or fingerprint.

The verb requires `--source` with a password-free PostgreSQL URL and
`--accept-source-stopped`. Its bounded standard input must contain exactly
`postgresPassword` and `encryptionKey`; token-named keys and other shapes are
refused. It requires the Hub service stopped, the window Closed and its
handback recorded. It refuses before it reads the source while imported drives
still wait for their route (`drive_routes_waiting`), unless
`--accept-missing-routes` is given. Repeating take-over for the same login, including its refresh successors,
reports `already_taken_over` and writes nothing. A different login in the
owner slot is refused (`slot_occupied`). It also refuses an
opaque refresh fence requiring a fresh sign-in (`fresh_sign_in_required`),
spent tokens, malformed or foreign-issuer tokens, missing or multiple source
rows, oversized values and a wrong encryption key. Only the dedicated take-over path
can introduce this origin; refresh successors keep it. Direct, provider and pasted tokens, token input to
`setup` or `migrate`, source credentials owned by an external refresher or on
the Fleet slot, source writes and Tesla sends outside a window remain refused.

A data backup holds no sign-in, and may be older than the last use of one. Every
restore therefore leaves one opaque fence with a fixed, reserved generation, so
a restored Hub takes over no source login and stores a sign-in only from its own
login. The fence cannot reach a new, empty data directory, which has no record
of an earlier use.

Status distinguishes `none_sent` (source login untouched), `attempt_recorded`
(refresh in progress, keep the source stopped until the outcome is known),
`completed` (Hub holds the login and the source copy may stop working) and
`sign_in_required` (sign in again in Hub). In our tests, the source application
kept refreshing its own copy after Hub refreshed. Only `none_sent` allows a
return to the source's stored login after signing out in Hub; the other states
require a new sign-in in the source application. Unknown progress is not proof
that no refresh was sent.

After an interrupted take-over, running the verb again checks for source
sessions again, and for the same login it reports `already_taken_over` and
writes nothing. If take-over fails and no login is stored, sign in with Tesla
in the ordinary way.

## A refused token refresh

A refresh token is single use, and Tesla does not say whether it consumed one
when it answers with an error. For the Legacy and Provider token endpoint, the
Hub assumes that a complete error answer issued no new pair, including 408,
425, 429 and 5xx answers. The exception is a 400 or 401 that says
`invalid_grant` or `login_required`: the token is then treated as dead. After
other error answers the same refresh token stays usable and may be sent again.
This keeps a passing Tesla outage from ending the sign-in. The assumption is
not proven. If Tesla had consumed the token, the new pair is lost and the owner
must sign in again; if Tesla also withdrew the whole grant on the second use,
the current access token could stop working before it expires. Fleet takes the
opposite rule: after any HTTP answer it does not send that refresh token again.

## Defensive defaults

- configuration rejects unknown fields and unsafe paths;
- non-loopback bind requires TLS;
- ordinary request bodies, concurrency, handlers, pack streams, logs, caches,
  retries, and shutdown are bounded;
- credential-like provider fields are stripped before retention;
- secrets enter through protected files or bounded standard input, not argv;
- log display, copy, and save redact credentials and identifying telemetry;
- service units use dedicated accounts and operating-system sandboxing;
- the program, the systemd unit and the Compose services set the core file size
  limit to zero, so that a crash leaves no memory image on the disk; a host
  that pipes core dumps to a handler program may ignore this limit, so check
  how that handler treats it;
- fake/development sources are unavailable in release operation; and
- migration and schema admission fail closed.

## Out of scope

This security model does not authorise testing Tesla, third-party source deployments, Apple, GitHub,
another vehicle, or another person's system.

Report product vulnerabilities privately under the [security policy](../../.github/SECURITY.md).
