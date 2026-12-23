# HTTP and sync API

The `/v1` read surface is the public foundation for paired clients. The signed,
content-addressed pack protocol remains available for efficient full-device
synchronisation. This release does not expose a general vehicle-control API.

Public capabilities are additive within an advertised API version. Clients
must discover support instead of assuming that an endpoint exists. Product
`2026.36.2` has an accepted bounded `hub-http-v1@1.0.0` binding with manifest
SHA-256
`b80d940e8edd15896c797f659dd76e08c8b2cf2229e8386d96342b1fa4c7d926`.
The accepted binding does not add routes beyond those advertised by discovery.
That record is historical: discovery now names the profile the Hub serves,
`hub-http-v1@1.3.0` (see Discovery below). The root `tesatlas-v1` contract,
with its separate specification and event stream, and the `hub-http-v1` 1.0.0
and 1.1.0 profiles have been retired and are no longer part of the protocol package.

## Transport and authentication

- Plaintext HTTP is accepted only on loopback.
- A non-loopback bind requires TLS.
- TLS-facing mirror routes require a paired-device bearer.
- Health (`GET /healthz`), readiness (`GET /readyz`) and the registered discovery route are intentionally unauthenticated on TLS and loopback, including automatic HEAD. Their response fields remain public for the Mac app, serving check and phone. Browser access still follows CORS admission.
- `POST /v1/pairings/{pairing_id}/claim` is the sole unauthenticated mutation
  and accepts only a live, single-use invitation.
- Internal Fleet Telemetry ingestion uses a separate private bearer and must
  remain on loopback behind the supervised receiver.
- Ordinary request bodies are capped at 4 KiB. Concurrency and handler time are
  bounded. The routes that need no bearer have request limits of their own, and
  a pairing claim must send its body within 5 seconds, so a device that is not
  paired cannot take the slots of those that are. A claim that gets no slot
  within 10 seconds ends in an empty `503`. One remote address may hold 32
  of the 128 connections; loopback counts towards the total only. Pack response
  streams use separate bounded file slots.
- On the plain loopback listener a browser's CORS preflight is answered without
  the local bearer. The request that follows it needs the bearer.

## Routes

| Method | Route | Purpose |
|---|---|---|
| `GET` | `/healthz` | Process and store health. |
| `GET` | `/readyz` | Service readiness: `{"status":"ready"}` or `{"status":"not_ready","reason":"<reason>"}` with one of six reasons. Collection attention never appears here. |
| `GET` | `/.well-known/teslatlas-hub` | Stable Hub identity, API versions, capabilities, build, sync protocol, and configured source route. |
| `POST` | `/v1/pairings/{pairing_id}/claim` | Claim one pairing invitation. |
| `POST` | `/v1/device/rotate` | Rotate the current device bearer. The prior bearer keeps serving for 24 hours, and retrying with it returns the same successor. Once the device's stored expiry has reached its absolute maximum lifetime, and until that time arrives, it returns the current bearer unchanged with `"reason": "max_lifetime"`; from the maximum on the bearer is 401. |
| `POST` | `/v1/device/revoke` | Revoke the calling device (no request body; any body is 400). `204`; every bearer of the device is then 401. Clients call it only when discovery advertises `auth.revoke`, which the Hub does whenever paired-device authentication is on. |
| `GET` | `/v1/vehicles` | List vehicles visible to the paired device. |
| `GET` | `/v1/vehicles/{vehicle_id}/current` | Get bounded current state. |
| `GET` | `/v1/vehicles/{vehicle_id}/drives` | Get one bounded, newest-first drive page. |
| `GET` | `/v1/vehicles/{vehicle_id}/drives/{drive_id}` | Get one closed drive. |
| `GET` | `/v1/vehicles/{vehicle_id}/drives/{drive_id}/positions` | Get one bounded page of a closed drive's positions. |
| `GET` | `/v1/vehicles/{vehicle_id}/charges` | Get one bounded, newest-first charge page. |
| `GET` | `/v1/vehicles/{vehicle_id}/charges/{charge_id}` | Get one closed charge. |
| `GET` | `/v1/vehicles/{vehicle_id}/charges/{charge_id}/samples` | Get one bounded page of a closed charge's samples. |
| `GET` | `/v1/vehicles/{vehicle_id}/sync/signing-keys` | Get the authenticated signing-key manifest. |
| `POST` | `/v1/vehicles/{vehicle_id}/sync/changes-since` | Request a signed no-op, changed set, or replacement for a verified base. |
| `GET` | `/v1/vehicles/{vehicle_id}/sync/manifest` | Get a signed sync manifest. |
| `GET` | `/v1/vehicles/{vehicle_id}/sync/noop` | Schema 2.2 no-op synchronization response. |
| `GET` | `/v1/vehicles/{vehicle_id}/sync/prepared-artefacts/{artifact_id}` | Get an available, signed prepared-map receipt for the current physical head. |
| `GET` | `/v1/vehicles/{vehicle_id}/sync/bundle` | Stream every pack of a bootstrap manifest as one framed response (`sync.pack_bundle`, `hub-sync-v1@1.6.0`; see Pack bundle). |
| `GET` | `/v1/vehicles/{vehicle_id}/sync/wait` | Long poll: answer when the vehicle has new data, or empty at the timeout (`sync.live_wait`, `hub-sync-v1@1.7.0`; see Live wait). |
| `GET` | `/v1/packs/sha256/{object_name}` | Stream one manifest-authorized immutable pack. |
| `POST` | `/v1/internal/fleet-telemetry` | Private supervised Fleet Telemetry ingestion. |

`/readyz` answers 200 `{"status":"ready"}` or 503 `{"status":"not_ready","reason":R}`,
where `R` is `catalogue_unavailable`, `lifecycle_quarantined`,
`published_content_unservable`, `collector_absent`, `collector_stale` or
`collector_auth_terminal`. Conditions you can fix while the Hub stays up (a refusal from
Tesla or a provider, a sign-in that still works but must be renewed, a Fleet refresh whose
outcome is unknown, a broken collector cadence and the like) are collection attention: they
appear in `tesatlas-hub status`, `doctor` and the Mac app, never in this body, and never
change the status code. The body and its headers keep the shape published since `hub-http-v1@1.2.0`, unchanged in 1.3.0; an
optional detail member and a cadence diagnostic are held for the next protocol
declaration. See [Configuration](configuration.md#sign-in-status).

`/readyz` is about the service, not about how much it holds. A history-only Hub
(`[import_source] mode = "history-only"`) that has imported nothing yet answers
`200 {"status":"ready"}`, because it can serve, and adds the response header
`x-teslatlas-history: no_history`; once a vehicle is imported the value is
`present`. Other Hubs do not send the header. A reason of its own was not added
because the `reason` list is closed in the published `hub-http-v1` profile and
strict clients reject a word they do not know. Probes that must not send traffic
to an empty Hub check the header; `curl -sI --cacert ca.pem https://HOST:PORT/readyz`
shows it. The container health check (`tesatlas-hub healthcheck`) reads `/healthz`
only, and the 7.0 app's Hub client reads neither endpoint.

One further body is outside the six reasons: on a collecting Hub whose credential
store cannot be read, `/readyz` answers `503` with `"reason":"credential_store_error"`
(history-only Hubs never read that store).

Pack objects are content-addressed and served only when an authorized manifest
references the digest and one of the vehicles that owns it is granted to the
paired device. Unknown, expired, orphaned, unauthorized, and ungranted digests
are rejected with the same empty 404.

A paired device reads only the vehicles it is granted at pairing. Every
vehicle-scoped route, the pack route included, answers an ungranted vehicle
exactly as it answers an unknown one, and `GET /v1/vehicles` lists only the
granted and published vehicles. The grants of a paired device are fixed when the
invitation is claimed, and no command changes them afterwards. To give a device
fewer or other vehicles, revoke it and pair it again with `--vehicle` (see
[CLI reference](cli.md#paired-devices-and-their-vehicles)). The revocation
applies to the next request on every route, packs included. Retiring a vehicle
hides it from the vehicle-addressed routes and from `GET /v1/vehicles` at once,
but a device that holds its grant can still fetch the vehicle's already
catalogued packs by digest until the device is revoked. The nil UUID is an
unknown vehicle on every route; its value never causes a 503.

## Physical history and prepared maps

For the full selected-car history, send both
`x-teslatlas-sync-profile: hub-sync-v1@1.4.0` and
`x-teslatlas-supported-schemas: 2.1,2.2` on the bootstrap manifest request,
or select another supported bootstrap profile with the same schema list.
A schema header alone can select the legacy vehicle software-updates
snapshot. Its car and settings rows can be the entire snapshot on a car
without software updates. Its sequence is independent of physical history.

A 1.8.0 bootstrap request can receive a common roots-only layout. For a
head with month chunks a client that supports rootless months explicitly
selects 1.9.0. On an empty 406 for 1.8.0 a reader can retry the head-bound
1.5.0 manifest if the Hub advertised the live overlay, or 1.4.0 otherwise.
After an interrupted bundle, a Hub that cannot establish which layout
the device selected returns an empty 404. Use the digest paths from the
verified manifest while the objects are still available, or request a new
manifest and check its identity before reusing any chunks.

The selected-car import publishes a complete signed PhysicalV3 schema-2.2 head.
The authenticated `changes-since` request negotiates the supported Hub Sync
profile; existing Protocol 1.3 requests retain their original response format.
Protocol 1.4 binds the request to the installation, account, vehicle, source
generation, selected car, and exact signed base manifest and receipt. An
unchanged head returns a signed no-op. An immediate predecessor may receive a
signed `physical_changed_set` with typed changed rows, removals, affected
projection IDs, impacted roots, and bounded context in up to 64 compressed
packs. A missing transition or older retained base receives a signed `409`
full-head rebase; an unknown or expired base is rejected. Full schema-2.2 packs
remain the bootstrap and capacity fallback. The Protocol 1.4 profile defines
the exact wire fields, signatures, and pack limits.

For a vehicle the Hub has also collected (it has a collection window, a
Hub-collected row or a recorded seam decision), each import plans the physical
head with the import seam before publishing it: the source rows carry the seam's
decisions (a session that lost is left out, a kept session takes its widened
bounds, a child inside the Hub's coverage is left out and any other follows the
session that stands for its own) and the Hub's own drives, charges, positions
and charge samples are added in the same physical form. A fresh 1.4 client
therefore bootstraps exactly the sessions and children the Hub holds, and an
existing client receives the seam's changes as one signed changed set (or a
full-head rebase); an unchanged import publishes nothing. Hub rows carry no
address reference; a Hub drive or charge names the source geofence its label
stands for, and a geofence made in the Hub has no reference there; a Hub charge
stands at the Hub position nearest its start, and a Hub charge sample without
charger power, energy added or ideal range has no physical form and is left out.

Only a head planned this way is served for such a vehicle: a head published
before the Hub collected it, its packs and its changed sets are no longer
served, also to a client holding its manifest or receipt. Until the next import
plans the head, or when a head cannot be planned (a Hub charge with no position
anywhere, or a value outside the physical range), a 1.4 bootstrap answers `406`
as for a vehicle without a physical base, a 1.4 `changes-since` answers
`schema_range_unsupported`, packs answer `404`, and prepared-map artifacts are
withheld; the importer logs why the head was withheld. A 1.3 client is served
the schema-2.1 lineage, which carries the seam and the Hub's rows.

An eligible completed UTC month may have a prepared-map artifact derived from
the same signed head. Its deterministic ID includes the source receipt and
window, style, geometry, and algorithm identity. The authenticated artifact
route returns `404` when the current head has no such artifact, allowing the
client to render locally. Its pack uses the same authorized digest download
route. A published receipt or focused host check is not evidence that the
physical phone selected the prepared path; that acceptance belongs in the
workspace master plan.

## Pack bundle

`hub-sync-v1@1.6.0` adds one route that moves a whole bootstrap snapshot in a
single streamed response. It exists because a first sync of a long history is
about a thousand packs of roughly 150 kB: fetched one request each, the cost of
a request (a round trip, the Hub's per-request work, the per-device stream
limit) bounds the rate, not the link. The bundle carries the same packs, byte
for byte, behind one authorisation, one catalogue pass and one stream slot. It
is additive: the per-pack route and every manifest are unchanged, and a client
that does not know the bundle keeps working.

```text
GET /v1/vehicles/{vehicle_id}/sync/bundle?manifest_id=M&from_chunk=N
Authorization: Bearer ...
```

- `manifest_id` (required) is the `manifest_id` of the signed bootstrap manifest
  the client holds, a physical (schema 2.2) head. `from_chunk` (optional,
  default 0) is the first `chunk_index` to send, in decimal digits. Each is given
  at most once and no other parameter is accepted. Anything else in the query is
  an empty 400, as is a `from_chunk` above the manifest's chunk count.
- The Hub serves the bundle only for the vehicle's current head. A manifest that
  is unknown, that has been superseded, that belongs to another vehicle, or whose
  vehicle is not granted to the device is the same empty 404. A client that gets
  a 404 for a manifest it fetched earlier asks for the manifest again and starts
  over, or falls back to the per-pack route, which still honours the pack leases
  the manifest recorded.
- The bundle follows the manifest layout the device was given last for that head.
  On the loopback listener, which has no paired devices, it follows the last
  manifest any client fetched since the Hub started; before the first one, a head
  with stable chunks is the 404 above.
- `401` is the usual empty bearer refusal. `503` with `Retry-After: 1` means the
  device or the Hub has no free pack-stream slot; an unreadable catalogue is a
  `503` without it.
- Capability: `sync.pack_bundle` in discovery (see Discovery). A client that
  does not see it uses the per-pack route.

A `200` has `Content-Type: application/vnd.teslatlas.sync-pack-bundle;version=1`,
`Cache-Control: no-store`, `Accept-Ranges: none` and an exact `Content-Length`.
`Range` is ignored; resume with `from_chunk`. The body is the frames of chunks
`from_chunk` to the last, in ascending `chunk_index`, with nothing before,
between or after them:

| Offset | Size | Field | Meaning |
|---|---|---|---|
| 0 | 4 | `chunk_index` | Unsigned, big endian: the chunk's `chunk_index` in the manifest. |
| 4 | 8 | `length` | Unsigned, big endian: the pack's `compressed_bytes`. At most 16 MiB. |
| 12 | 32 | `sha256` | The pack's SHA-256, raw bytes (not hex): the digest the manifest names for that chunk. |
| 44 | `length` | `bytes` | The pack, identical to the body of `GET /v1/packs/sha256/{sha256 as hex}.sqlite.zst`. |

A frame is `44 + length` bytes and `Content-Length` is their sum, so a bundle
from `from_chunk` = N is the tail of the bundle from 0 starting at frame N. A
client:

1. checks each frame's `chunk_index` is the one it expects (N, N+1, ...), its
   `sha256` is the manifest's digest for that index and its `length` is the
   manifest's `compressed_bytes`, before it reads the pack bytes;
2. hashes the bytes and compares them with the manifest's digest, exactly as it
   does for a pack fetched on its own: the manifest signature, not the framing,
   is the trust anchor, and the frame's `sha256` is only a cross-check;
3. treats a body that ends short of `Content-Length`, or an aborted response, as
   a failed bundle: it keeps the frames it verified and requests again with
   `from_chunk` set to the index after the last one it kept.

The Hub checks every pack against its digest before it sends the frame, so a
damaged file ends the response (the connection is aborted, not closed cleanly)
after the frames before it, and the same refusal follows on a resume at that
chunk. It rechecks the bearer and the device's grant of the vehicle every 250 ms
while the body is delivered, so a revocation ends the response too. A bundle also
ends, as an aborted response, after 30 minutes; the client resumes with
`from_chunk`.

A bundle takes one pack-stream slot for its whole life, counted in the same
per-device limit (two) and global limit (eight) as single-pack streams. A
`HEAD` returns the headers, `Content-Length` included, and takes no slot.

### Per-pack cost

The per-pack route does its authentication, vehicle scope and catalogue lookup
on every request, and checks the bearer (and the lease of a pack that is no
longer current) again every 250 ms while the body is delivered. The Hub now
remembers, per pack file, that the file has been checked against its digest, and
streams it from the file on later requests instead of reading and hashing it
again. A remembered check holds only for the
exact file it was made on (device, inode, size and both change times) and only
once the file has been unchanged for three seconds; a pack rewritten in place is
read and checked again. The answers and bytes of the route do not change.

## Live wait

`hub-sync-v1@1.7.0` adds one route a foreground client holds open so that it
learns of new data within a second of the Hub publishing it, over the connection
it already has. It carries no data: it says that there is something to fetch,
and the client then runs `changes-since` as it always does. It is additive and
includes 1.6.0; a client that does not see the capability never calls it.

```text
GET /v1/vehicles/{vehicle_id}/sync/wait?after_live_sequence=N&timeout_s=25
Authorization: Bearer ...
```

- `after_live_sequence` (required, decimal digits) is the `live_sequence` the
  client last saw, 0 for none. `timeout_s` (optional, 1 to 25, default 25) is
  how long the Hub may hold the request. `after_head_sequence` (optional) is the
  head the client holds; without it the head at the start of the wait is
  the baseline. Each at most once; no other parameter. Anything else is an empty
  400.
- `200` `{"live_sequence": M, "head_sequence": H}` (`Cache-Control: no-store`)
  as soon as `M` is not `N` or the head is not the expected one. A client whose
  `N` is behind is answered at once. A client whose `N` is above the Hub's (the
  Hub restarted; its sequences restart at the restart time in milliseconds) is
  answered at once too, and catches up with `changes-since`.
- `204`, empty, when `timeout_s` passes with nothing new: wait again.
- `401` and `404` are the bearer and vehicle-grant refusals of the other
  routes (an ungranted vehicle is the answer for an unknown one). Both are
  checked again every 5 seconds while a wait is open, so a revoked device or a
  removed grant ends its wait with the same answer, and once more before a held
  wait answers with anything published while it was held.
- An empty `503` at any point means that the catalogue could not be read. It says
  nothing about the bearer or the vehicle: back off and wait again.
- `409`, empty: another wait of the same device replaced this one. `503` with
  `Retry-After: 5`: the Hub already holds 64 waiters of other devices.
- The first wait of a vehicle reads its head before it answers, so even an
  immediate answer names the head the Hub serves.
- `HEAD` checks the route, bearer and grant and answers `204` at once.

Bounds: one wait per device (a second wait of the same device replaces the
first, whatever the vehicle), 64 in all. A wait takes no pack-stream slot and
does not count against the in-flight request cap or the 15 second handler
timeout of the other routes; the 25 second ceiling keeps NAT and URL-session
idle limits out of play. A client that goes away frees its wait at once.

The loop a client runs: on `200` call `changes-since`, apply the result, wait
again with the `live_sequence` of the answer; on `204` wait again; on any error
back off (1, 2, 5, 15, 60 seconds); stop when the app leaves the foreground.
While idle that is one small request every 25 seconds.

The sequence is advanced by the Hub, by one for every applied change to what a
client reads: an incremental view refresh, a live journal step, a new head. The
wake follows the change by under a second.

## Discovery and drive queries

`GET /.well-known/teslatlas-hub` is not secret-bearing and is never cached
(`Cache-Control: no-store`). Its `hub_id` is the stable installation UUID.
`api_versions` currently contains `"1.0"`, `protocol` is `teslatlas-sync` and
`protocol_major` is `1`, so Home Assistant keeps working unchanged. The
`profile` member always names the wire profile the Hub serves,
`hub-http-v1@1.3.0`; it is the wire profile revision, which the `version` field
(the Hub product version, `2026.36.2` for the accepted cohort) is not.

`capabilities` contains only implemented and currently usable surfaces: a token
is advertised only when its routes are served, so the set is computed from how
the Hub runs.

| Token | Advertised when |
|---|---|
| `query.vehicles`, `query.current` | Always. |
| `query.drives`, `query.charges`, `query.charge.samples`, `query.positions`, `sync.packs` | The Hub holds its protected cursor-signing key. All five or none. |
| `auth.revoke` | Paired-device authentication is on, as on the TLS-facing router: only then is `POST /v1/device/revoke` served (a trusted local router answers it `404`). |

`sync.pack_bundle` is advertised only to a discovery request that carries
exactly one `x-teslatlas-sync-profile: hub-sync-v1@1.6.0` header, and only when
`sync.packs` is: its spelling is outside the `hub-http-v1@1.3.0` token grammar,
so every other client reads the 1.3.0 document byte for byte as before. It
follows the 1.3.0 tokens in the list. A client that does not send the header
may still call the route; the token only tells a client that it exists.

`sync.live_wait` follows the same rule for `hub-sync-v1@1.7.0`, which includes
1.6.0: a request that selects 1.7.0 reads both `sync.pack_bundle` and
`sync.live_wait` (in that order, after the 1.3.0 tokens), a request that selects
1.6.0 reads `sync.pack_bundle` only, and any other request reads the 1.3.0
document unchanged. A Hub that serves the `hub-sync-v1@1.5.0` live overlay
also names `sync.live` after `sync.live_wait` to a request that selects 1.7.0,
so an App negotiates the overlay and the wait together.

Tokens appear in the order of the `capabilities` list in the profile's
`profile.json`; the contract treats the list as a set. A TLS-facing Hub, which
has both its cursor key and paired-device authentication, advertises all eight
tokens. An unsigned loopback test or recovery instance, without the key,
advertises only `query.vehicles` and `query.current`. `query.enrichment`, the
ninth token of the profile, is not advertised: it requires the `attributions`
member, which this Hub does not emit.

`GET /v1/vehicles/{vehicle_id}/drives` requires the same paired-device bearer
as other non-loopback mirror reads. Query parameters are:

- `from_ms`: inclusive UTC Unix epoch milliseconds; default `0`.
- `to_ms`: exclusive UTC Unix epoch milliseconds; default the maximum signed
  64-bit value.
- `limit`: result count from `1` through `500`; default `100`.
- `cursor`: opaque continuation value returned as `next_cursor`.

The time bounds must be nonnegative and `from_ms` must be less than `to_ms`.
There is no duration cap; the indexed keyset query and result limit bound every
request. Pages sort by `(started_at_ms, id)` descending (`start_date_ms` carries
the same value until the alias removal). A cursor is bound to
the vehicle and exact time bounds. Clients must not parse, manufacture, log, or
reuse it with different filters. Pagination is never offset based.

Public drive objects include `vehicle_id` and projection values, but exclude
source-private `car_id` and projection-maintenance `optimized_at_ms` fields.
Responses use `Cache-Control: no-store` and a strong `ETag`. Send that value in
`If-None-Match` to receive `304 Not Modified` when the page bytes are unchanged.

`GET /v1/vehicles/{vehicle_id}/charges` takes the same query parameters, bounds,
cursor rules and caching headers as the drive list. The positions of a drive and
the samples of a charge page the same way, with `limit` from `1` through
`2048`; an unknown or unfinished parent answers `drive_not_found` or
`charge_not_found` whatever the query says. The positions of an imported drive
that the Hub does not hold answer `503 service_unavailable`, never an empty page.
The message tells the cases apart: the Hub still has to read them from its source,
it reads none while it records all the time, or an import merged the drive with
another one, which no later read changes. The single-drive and single-charge
routes ignore any query string. The table above and the routers in
`src/api/server.rs` are kept equal by the test `route_docs` (run
`cargo test --locked --lib route_docs`): adding a route without a table row, or a row
without a route, fails it.

Drive-query failures use an `error.code` plus human-readable `error.message`.
Stable codes are `invalid_query`, `invalid_time_range`, `invalid_limit`,
`invalid_cursor`, `vehicle_not_found`, and `service_unavailable`. Authentication
failures retain the paired-device error contract.

`/v1/events` and `/v1/data-quality` are intentionally not advertised yet. The
current sync journal cannot provide a complete source-independent replay across
imports, and the current projections cannot truthfully infer historical data
completeness after raw-data pruning.

## Pair a device

Create a short-lived invitation on the Hub host:

```sh
runuser -u tesatlas -- /usr/bin/tesatlas-hub \
  --config /etc/tesatlas-hub/config.toml pair \
  --label "Tesatlas iPhone" --expires-in-seconds 900
```

On an interactive terminal the command prints a QR of the pairing link above
the link. Scan it with the iPhone Camera or from the pairing screen of the
Tesatlas App, or paste the link into the App. `--no-qr` prints the link only;
`--qr` prints the QR when output is not a terminal. `--json` output has no QR.

The displayed QR and link contain secret-bearing claim material. Do not
screenshot, log, email, or reuse them. Revoke a paired device from the local CLI
if a client is lost.

`pair` needs the Hub stopped; `control pair` creates the same invitation while
it serves. Add `--vehicle UUID` (repeatable) to grant only those vehicles, or
`--all-vehicles` (the default) to grant every vehicle active when the
invitation is claimed; the output names the scope.

## Errors and request IDs

Responses include `x-request-id` when the request reaches the router. Preserve
that identifier in a redacted bug report. Never attach bearers, pairing
payloads, precise locations, or pack contents to a public issue.

## Accepted evidence boundary

The accepted records for product `2026.36.2` cover synthetic journeys against a
Hub built from source, on macOS 27 on Apple silicon and on Debian 13.6 on ARM64.
A packed TypeScript client and two clients that have since been retired checked
pairing, bearer rotation, current and history reads, bounded pagination and
restart behaviour.

They do not establish an installer, a notarised or service-managed release, real
Tesla data, the oldest operating system versions the Hub declares, production use
or every platform and client combination.
