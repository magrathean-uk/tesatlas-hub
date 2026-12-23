# M02-T01 Token guard and collection windows - design sheet (round 2)

Basis: hub@fdf932b. Paths are relative to the hub root unless they start with `.plan/`, `macos/`
(hub AppKit app, `macos/TeslatlasHubApp/TeslatlasHubApp/`) or `~`. Facts carry `path:line`;
"inferred" marks inference. This is the clean-room interface for the T02, T03, T04, T08, T09 and
T10 writers: behaviour, states, names and interfaces only; no code is quoted. Proposed names are
neutral (`.plan/ARCHITECTURE.md` Conventions, Naming). Round-1 answers: `review-r1-answers.md`.

## 0. The rule
The Hub sends Tesla traffic only with its own credential, only on the host a signed G-approved grant
names, only while that window is Open, and only through one egress gate; one refresh at a time
across Legacy and Fleet. It never reads, stores, loads, uses or refreshes the source application's
credential, and no flag, setting, confirmation, environment variable, restore or recovery changes
that. Outside a window the Hub sends nothing to Tesla, including sign-in exchange, vehicle
discovery, Fleet setup, telemetry configuration and its own token refresh (manager ruling 3; G may
relax refresh, section 8), and keeps history current by read-only import (DEC-001, DEC-002 in
`.plan/DECISIONS.md:4-20`).

Terms. *Source credential*: anything the source application holds for Tesla access (token rows,
their ciphertexts, its encryption key, or a pair decrypted from them). *Own credential*: a pair the
Hub itself received in the response to its own authorisation-code exchange (1.1).

## 1. Credential origins and provenance
### 1.1 The one allowed origin: `OwnLegacyExchange`
Today the Mac app performs the code exchange itself (`macos/.../TeslaAuthWindowController.swift:115-119`,
`:326`) and pipes the resulting tokens to `setup` on stdin (`HubController.swift:4150`); `setup` also
accepts any token files or stdin JSON (`src/application/main/cli.rs:359-385`) and `migrate` has a
fresh-token branch (`src/application/main/migration.rs:395-403`). Any of those admits a decrypted
source pair under an own label. After M02:
- No production input accepts an access or refresh token. `setup` takes only an authorisation code,
  its PKCE verifier and redirect URI as bounded stdin JSON (4 KiB). The Hub posts the exchange
  itself through the egress gate (section 4), so it needs an Open window; the code is one-use and
  always mints a new chain, so even a code obtained elsewhere cannot share the source chain.
- Only the in-memory response of that exchange can be persisted with origin `OwnLegacyExchange`.
- `setup-fleet` token input (`cli.rs:388-398`) is removed; Fleet is parked for this plan (DEC-001):
  stored Fleet pairs are refused at load and the gate refuses Fleet endpoints (`provider_parked`).
- Provider mode (`src/runtime/config.rs:1072-1090`, `src/auth/legacy_auth/endpoint.rs:41-47`) stays
  backlogged; a grant names `legacy` only.
- The Mac app opens Tesla sign-in only while `window status` reports Open and hands the code, not
  tokens, to `setup` (T08). The browser page itself is the owner's session, not Hub traffic.

### 1.2 Provenance inside the envelope (replaces the round-1 stamp file)
Own pairs use a new envelope version whose clear header carries format id, origin kind, host id,
chain id (random, minted at the exchange) and generation, and whose AEAD associated data is the
canonical header. Key file and ciphertexts keep the existing recoverable replace protocol
(`src/auth/legacy_owner_credentials.rs:133`); there is no second publication, so a crash, rotation or
interrupted replace cannot split provenance from bytes. A rotated pair is re-encrypted with the
same chain id and the next generation in the same write. Admission is a pure header check that runs
before key selection or decryption, published by T02 as `own_envelope_admit(header bytes, this host)`:
- Header absent, unknown format (every pre-M02 and source-format ciphertext, including pairs
  migrated with the source key as Hub key at `src/application/main/control.rs:182`):
  `unknown_origin`.
- Host id not this host: `host_mismatch`. Then AEAD decrypt authenticates the header.
- Older own material (restored or stale): admitted by header, then refused by the fences when its
  input generation is already consumed (5) or by Tesla (re-login, 3).
Every refusal surfaces re-login needed; none decrypts, none manufactures provenance.

**Host id (T02).** Lib function returning a digest of the macOS platform UUID (inferred readable
without privilege; inferred distinct in the guest, since Tart assigns a per-VM machine identifier;
a cloned VM may share it, so M08-T03 records both ids). Tests inject it. T03 uses it for grants.

### 1.3 Every source-credential path and its refusal
| # | path | after M02 (owner) |
|---|---|---|
| 1 | capture, one session `src/import/source_db/reader/capture.rs:203`, `:258-259`; parallel `:303`, `:389-390` | no token option (T02) |
| 2 | direct capture `src/import/source_db/direct.rs:121`, `:170-295`, `:424-426` | field and flag removed (T02) |
| 3 | carrier `src/import/source_db/reader/connection.rs:11` and token SQL `:40`; queries and validation `reader/credentials.rs:7-17`, `:37-40`, `:63-87`, `:99-118` | carrier, SQL and module deleted; no read SQL names the source token relation (T02) |
| 4 | importer plumbing `src/import/source_db/importer.rs:533-608`, `:747-774`, `:782-804`, `:872-911`, `:1061-1175`, `:1335`, `:1460` | removed; leftover requests return `source_credential_disabled` (T02) |
| 5 | source check `reader/diagnostics.rs:336`, `:404-405`; report `src/application/main/source_check.rs:98-99`, `:206`; flag `cli.rs:419-420` | lib never inspects, report fields gone (T02); flag removed (T10) |
| 6 | `migrate` with source key: `cli.rs:488`, `:507-511`; `migration.rs:274-281`, `:353-359`, `:378-393`, `:490-508`; fresh tokens `:395-403`; persist `control.rs:182` | branches removed, parsed values refused (T02); flags removed (T10) |
| 7 | `setup` token input `cli.rs:359-385`, persist `control.rs:160-172` | replaced by code exchange (1.1) (T02 lib and `control.rs`; T10 CLI) |
| 8 | envelope with an external key `src/auth/source_token_envelope.rs:3-8`, `:37`, `:53`, `:102` | source format no longer decrypted anywhere; module keeps its neutral name (no rename, so `src/lib.rs:25` and `src/application/main.rs:69` change only for removed items) (T02) |
| 9 | persistence validation `legacy_owner_credentials.rs:146` (decrypts the input being persisted) | validates only the fresh exchange result (T02) |
| 10 | load boundaries `legacy_owner_credentials.rs:202`, `:249`, `:260`; `src/auth/legacy_auth/effective.rs:117`; `src/auth/credentials.rs:944`, `:1686`; Fleet `src/auth/fleet_credentials.rs:271`, `:307`, `:608`, `:1024-1078` | header admission before key open (T02) |
| 11 | raw store loaders `src/storage/db/legacy_credentials.rs:808`, `src/storage/db/fleet_credentials.rs:131` | return no row that fails admission (T04) |
| 12 | loader callers: diagnostics `src/runtime/diagnostics.rs:348`, `:380`; readiness `src/application/main/dispatch.rs:512`; preflight `src/platform/macos_launch_agent.rs:403` | covered by 10 and 11; diagnostics reports `unknown_origin` (T02) |
| 13 | legacy key binding v51-to-v52 `src/storage/db/legacy_credentials.rs:113-135` | deleted (T04) |
| 14 | removal `legacy_owner_credentials.rs:178`, `src/storage/db/fleet_credentials.rs:617` | not settlement: own-credential removal, kept and allowed without admission |
| 15 | Fleet migration trigger `dispatch.rs:620` into `src/auth/fleet_credentials.rs:1032` | refuses unadmitted legacy material without decrypting or minting provenance (T02) |
| 16 | credential recovery export `src/auth/credential_recovery.rs:123`; restore decrypt `:230`, publish `:264`; verb `cli.rs:591` | export and restore admit only own-envelope material of this host before key access; legacy payload formats refused unopened (T02) |
| 17 | backup creation `src/storage/db/maintenance.rs:470` (called `:628`) | backup copy drops credential rows that fail admission before publication (T04) |
| 18 | data restore `src/storage/data_recovery.rs:396` (called `dispatch.rs:443`); token row kept today (`src/storage/data_recovery/tests.rs:874-880`) | restore drops non-admitted credential rows in its transaction, never writes window files (T04); refused unless window Closed (T10) |
| 19 | config `deny_unknown_fields` `config.rs:1072-1073`; import source URL and key only `config.rs:1696-1715` | unchanged; credential-shaped keys rejected (T02) |
| 20 | environment: test hook only `src/auth/legacy_auth.rs:60` | no variable changes policy (T02) |
| 21 | Fleet setup on raw tokens `src/collection/collector/fleet_setup.rs:216`, `:251`; setup `:301`; telemetry refresh `:120`, `:139`, `:165`; refresh request `src/collection/collector/terrain.rs:656` | raw-token entry removed (T02); all sends gated (4), Fleet parked |
| 22 | Mac app: SSH script reads the whole container environment `macos/.../SourceDiscovery.swift:72`, `:79`, `:94`; key written locally `SourceServerImporter.swift:496`, `:100`, `:517`; CLI key argument `HubController.swift:3683`; manual and guided key inputs `ImportSheetController.swift:152`, `HubController.swift:3508`, `OnboardingWindowController.swift:1883`; own exchange `TeslaAuthWindowController.swift:326` | T08 (section 7) |
Negative coverage (round-1 review): scripts, tools and packaging hold no further live credential
ingress. Refusal text everywhere: source credentials are disabled; sign in with the Hub's own login.
No `--force`, acknowledgement, setting or variable bypasses it.

## 2. Window grant (manager ruling 1 and 2)
### 2.1 Format
A grant file (4 KiB max) holds a body and an Ed25519 signature over the body's canonical JSON (the
Hub already signs with `ed25519-dalek` and `serde_jcs`, `Cargo.toml` dependencies;
`src/sync/manifest_signing.rs:6`, `:49`). Strict parse, unknown fields refused. Body fields:
`format` (`window-grant/1`), `grant_id` (UUID), `host_id`, `provider` (`legacy`), `starts_at`,
`expires_at` (UTC), `approver` (exactly `G`), `reason` (at most 200 characters), `approval_ref`
(required, the record of G's approval), `issued_at`, `issuer_key_id`, `ledger_seq`,
`ledger_entry_digest`.

### 2.2 Issuer (this Mac only)
- Verb `window issue` (lib command, T03 logic, T10 wiring) takes the body fields, the issuer key file
  and the ledger path, appends the ledger entry, syncs it, then writes the signed grant. The guest
  grant for M08-T03 is issued here like any other and copied in over SSH.
- Key custody: Ed25519 private key in 1Password (<issuer-key-item>), read
  per session with `op-cached --path` into the private cache as a 0600 file and passed by path.
  Never in a repository, the lab, the data dir or the login keychain (one custody path only).
  `window issuer-init` creates the key pair and the ledger once; G stores the private key in
  1Password (procedure in T05's doc). The public key goes to each Hub with `window trust`.
- Ledger: `~/dev/machine/records/teslatlas/window-grants/ledger.jsonl` (dir 0700, file 0600,
  internal and durable). Header line names the issuer host id and key id; each entry carries the
  full body digest and the previous entry's digest (hash chain).
- Issuer refuses, writing no grant, when: key file missing, unreadable, wider than 0600 or wrong
  length; key id differs from the ledger header; ledger missing (outside `issuer-init`), unreadable
  or chain broken; run on a host other than the ledger's issuer host; approver not exactly `G` or
  `approval_ref` empty; `expires_at` not after `starts_at`, already past, or length over the
  ceiling (2.4); the interval, widened by `GRANT_GAP` (15 min, absorbs inter-host clock skew),
  overlaps any recorded grant for any host; ledger append or sync fails.

### 2.3 Hub verification (before any Tesla traffic)
`window trust FILE` stores the issuer public key and key id in the data dir and starts a fresh Hub
ledger with a trust epoch (now); refused unless Closed. `window open --grant FILE` refuses, with a
stable reason code and no state change, unless all hold: trust record present; key id matches;
signature valid (strict); format known; `host_id` equals this host; `approver` exactly `G`;
`provider` `legacy`; `expires_at` after `starts_at` and after now; length within ceiling;
`issued_at` after the trust epoch; `grant_id` not in the Hub ledger; Hub ledger present and chain
intact; state Closed; host claim free (6); no import holding the window lock; clock valid (2.6).
The ledger match is carried by the signature: the issuer signs only after appending the entry, and
the Hub records the body digest so receipts (M02-T07, M08) match it to the issuer ledger. An own
credential is not required to open: sign-in happens inside the window; collection starts only once
an admitted own credential exists.

### 2.4 Code ceiling (proposed: 4 hours)
`WINDOW_CEILING` is a compile-time constant in the window module, enforced by issuer and Hub; no
config, flag or variable. It covers the M04-T04 journey (one drive, a charge or its useful part,
sleep onset, the S2b idle sample) and bounds each window to about one managed refresh (inferred:
Owner API access tokens live about 8 h). G confirms it at M02-T07; changes are reviewed code.

### 2.5 States and persistence
Closed -> Pending (now before `starts_at`) -> Open -> Closing(reason) -> Closed. Close reasons:
`expired`, `operator_close`, `relogin_needed`, `owner_api_refused`, `clock_invalid`, `reboot`,
`state_unverifiable`. Data dir `window/` (0700): `trust.json`, `state.json` (state, grant digest,
effective deadline inputs from 2.6, watermark) and `ledger.jsonl` (hash-chained lines: `consumed`,
`opened`, `resumed`, `closed` with handback). All 0600, atomic replace or append, file and
directory sync. The `consumed` line is synced before state becomes Pending or Open. Fail closed:
missing, corrupt or chain-broken ledger or state while a trust record exists refuses every open
until `window trust` is rerun, which sets a new epoch and so kills every earlier grant. Backups and
restores never carry `window/`. No token, VIN or coordinate in any of these files.

### 2.6 Hard expiry and clocks
At open the Hub records wall time, a sleep-counting monotonic reading (inferred: the Darwin
monotonic clock counts sleep while the uptime clock does not; T03 confirms and tests through an
injected clock) and the boot session id (inferred readable by sysctl). Effective deadline = the
earlier of wall `expires_at` and open reading plus the authorised remainder. A watermark (highest
wall time seen) is persisted at each recheck. Checks every `CLOCK_RECHECK_SECONDS` (60 s,
`src/auth/legacy_auth/state.rs:36`) plus a timer to the deadline: wall time below the watermark,
or wall elapsed short of monotonic elapsed by more than 5 s, closes `clock_invalid` (catches
repeated small rollbacks); the epoch floor (`state.rs:674`) also applies.

### 2.7 Automatic stop and Closing
At the deadline the egress gate (4) stops issuing permits; streams are cancelled; retries end
because each attempt needs a new permit; the collector is signalled to stop. A token exchange that
began before the deadline may finish within `EXCHANGE_WAIT_AT_MOST` (60 s,
`src/auth/legacy_auth/schedule.rs:96`); the window stays Closing, keeping lease and host claim,
until that exchange is persisted or its started receipt stays unresolved and so fences (5). Then
the lease is released (`src/storage/db/maintenance.rs:944`), the claim released, and the handback
record synced; only then Closed. No operator needed; the API keeps serving.

### 2.8 Service supervisor
Today a collector exit ends `serve` (`src/application/main/macos_service.rs:430`). After M02 a window
supervisor owns the collector slot in `serve` (`dispatch.rs:813`, `:841-848`) and in the macOS
service: started Closed or Pending it serves the API only; it notices Open within 5 s (state file
watch, inferred adequate) or at `starts_at`, starts the collector, restarts it with backoff after a
failure inside the window (gap recorded), and drives 2.7 at the deadline. `observe` (`dispatch.rs:887`)
needs an Open window and is capped at the time left. The config collector switch
(`migration.rs:23-31`) no longer starts anything by itself.

### 2.9 No silent extension; restart
No extend verb; a consumed grant never reopens; restart never moves the deadline; config reload
cannot touch it. At start: Open or Pending, same boot, clock checks pass, before the deadline:
resume until the original deadline, retake lease and claim, log `resumed`. Different boot: close
`reboot` (elapsed authorised time cannot be established; a new grant is needed). At or past the
deadline: one close, `expired`, `closed_at` = deadline. Unreadable state: Closed plus
`state_unverifiable`. A crash in Closing completes the close at start (idempotent).

### 2.10 Handback and import admission
Close writes: grant id, effective `opened_at`, `closed_at`, reason, coverage (open interval minus
recorded collector gaps, `cli.rs:324-333`), and per-table Hub high-water marks for drives, charges
and positions. Import (and data restore) is admitted only in Closed with the last handback synced,
under the window lock held shared for the whole import; `window open` needs it exclusive, so an
open during import is refused `import_running`, and import during Pending, Open or Closing is
refused `window_active`. This replaces the config guard (`migration.rs:67-77`). Row-level seam
(proposed owner M03-T04, manager ruling 6): positions inside coverage keep the Hub's rows and import
the rest, keyed per vehicle and timestamp; a drive or charge crossing either window edge is taken
complete from the source and the Hub's partial session is superseded and linked, never both
counted; network-loss gaps import from the source; each table's cursor advances in the same
transaction as its rows, so a crash replays idempotently on natural keys.

## 3. Failure states
| state | trigger | operator sees | Hub does |
|---|---|---|---|
| refused | any 2.2 or 2.3 check | non-zero exit, stable reason code; status unchanged | no state change, no file read beyond the grant, no network |
| expired | deadline, running or at restart | window expired at T, collection stopped, read-only import | 2.7; ledger close; handback |
| re-login needed | exchange rejected (invalid grant or 401), reused or fenced generation (`src/storage/db/legacy_credentials.rs:470`; `src/auth/fleet_credentials.rs:394-398`, `:782-825`), admission failure | re-login needed; window closed `relogin_needed` | stops refresh and traffic, account `auth_terminal` (`src/collection/collector/authentication.rs:1375-1381`); never retries; survives restart; recovery: new window, fresh code exchange |
| Owner API refused | `.plan/archive/MASTER_PLAN.md:358` | own state, not a credential failure | closes `owner_api_refused`; never polls |
| network loss | sends fail | open, offline since T | backoff (`config.rs:288`); gap recorded; due refresh retried only while Open; deadline unaffected; gap filled by import |
| clock invalid | 2.6 | clock invalid, window closed | fails closed |
| reboot | boot id changed | window closed `reboot` | needs a new grant |

## 4. Egress gate (one chokepoint for Tesla traffic)
A process-wide gate in the window module, closed by default, opened only by the supervisor with a
verified grant. Every Tesla send asks it for a permit immediately before sending:
`src/auth/legacy_auth/attempt.rs:399-402`, `src/auth/legacy_auth/wire.rs:251`, `:301`,
`src/api/owner_api/legacy_requests.rs:619`, `src/api/fleet_api.rs:1588`, stream connect
`src/collection/tesla_stream/session.rs:1372`. A permit names provider and deadline; request
timeouts are cut to the time left; Fleet endpoints are refused (`provider_parked`); a stream holds a
cancellable permit for its life; token-exchange permits carry the 60 s grace of 2.7. Refusal is
`window_closed`, never retried. This covers setup discovery, Fleet setup, telemetry configuration,
request-triggered refresh and own refresh (1.3 row 21) without per-caller policy. Local health
checks (`src/application/main/healthcheck.rs:69`) and geocoding are not Tesla traffic.

## 5. One refresh fence
**Rule.** A refresh begins only in the process holding the live collector lease, only while no
refresh of either origin is unresolved, and only for an input generation never fenced. The lease
exists only inside a window (2.7, 2.8), so refresh is window-bound twice: lease and gate.

**Mechanism (T04).** `begin_legacy_refresh` (`src/storage/db/legacy_credentials.rs:176`) and
`begin_fleet_refresh` (`src/storage/db/fleet_credentials.rs:233`) each check, in one immediate
transaction: unresolved `started` receipts bound to either origin (Legacy `legacy_credentials.rs:788`
and Fleet `fleet_credentials.rs:262`, through `legacy_refresh_receipt_bindings` and
`fleet_refresh_receipt_bindings`, `src/storage/db/schema_floor.sql:607`, `:634`) as the active
exclusion; the consumed-input fences of the own origin (`schema_floor.sql:513`, `:647`) as history,
kept separate; and the lease. Lease proof: today `HubStore` holds no lease (`src/storage/db.rs:350`)
and the lease value returns to the supervisor (`maintenance.rs:866`, `:912`, `:944`). T04 adds a
lease capability registered on the exact store handle that acquired it and cleared on release; begin
requires that handle's capability, its instance id matching the lease row and the row unexpired,
inside the same transaction. The process data-dir lock (`src/platform/user_lifetime_lock.rs:3`,
`:74`) is held by the same process. Signatures unchanged; call sites `src/auth/credentials.rs:330`
and `src/auth/fleet_credentials.rs:808` stay as they are.

**Contradictions met (one rule above reconciles them).**
| source | says | verdict |
|---|---|---|
| `docs/architecture/security-model.md:19` | resident collector is the sole refresh owner | becomes "the lease holder refreshes only the Hub's own chain, inside a window" (T05) |
| `docs/guides/collection-paths.md:37` | Hub reads the source token during migration | contradicts DEC-001; delete (T05) |
| `collection-paths.md:38` | Hub refreshes automatically | only inside windows (T05) |
| `collection-paths.md:42` | run only one logger | separate chains, one Hub collector (T05) |
| `docs/releases/release-notes-v1.0.0-beta.1.md:40` | run only one owner of a refresh token | matches the DoD grep; added to T05 and reworded (manager ruling 4) |
| `docs/releases/release-notes-2026.36.1.md:57` | exclusive ownership at cutover | historical; not a grep hit; unchanged |
| `src/auth/credentials.rs:3` | Hub owns one encrypted source pair | becomes the Hub's own pair (T02) |
| `src/runtime/config.rs:645-648`, `:1088` | Legacy default; managed auth on | consistent under gate and fence |
| `migration.rs:67-77` | history-only import needs collection off in config | replaced by 2.10 (T02 removes, T10 adds) |
| MASTER_PLAN `:372`, `:373` | stop the source before ownership; source-token import as option | superseded by DEC-001 (archive frozen) |
| MASTER_PLAN `:413`, `:447`, `:448`, `:468` | one fence; source keeps its chain; Hub refreshes its own grant | consistent |
| MASTER_PLAN `:504` | handover quiescence | backlogged by DEC-001 |

## 6. One collector across this Mac and the macOS 13 guest
1. Process: data-dir lock (`user_lifetime_lock.rs:3`, `:74`).
2. Store: singleton collector lease (`maintenance.rs:863-955`) with the 5 lease capability.
3. Host: an exclusive non-blocking lock on one fixed per-user path outside the data dir, held from
   Open to Closed; a second Hub on the same host is refused `collector_busy`.
4. Across hosts (no live lease, manager ruling 1): grants are signed, name one host, and the single
   issuer refuses overlap (with `GRANT_GAP`) across all hosts; each Hub refuses another host's
   grant (`host_mismatch`) and another host's credential (1.2). Overlap therefore needs the
   issuer key outside its custody. Partition has no effect: each Hub stops on its own clock.

## 7. Source key removal from the Mac app (T08, before T06)
Remove source-key extraction, transport, files and UI: the SSH script selects named database
fields through an allow-list and never reads the whole environment or the encryption key
(`SourceDiscovery.swift:72-94`); no key file is written (`SourceServerImporter.swift:496`); no key
argument (`HubController.swift:3683`); manual and guided imports lose the key input
(`ImportSheetController.swift:152`, `HubController.swift:3508`, `OnboardingWindowController.swift:1883`)
and keep working history-only. Sign-in: the app stops exchanging codes (`TeslaAuthWindowController.swift:115-119`,
`:326`), requires an Open window, and passes code, verifier and redirect URI to `setup`.

## 8. If G allows own-token refresh outside windows
Only the Hub's own refresh changes: the gate gains a refresh-only permit for the token endpoint,
issued outside windows to a refresh task that holds the lease; T03 adds a between-window refresh
schedule and the lease is taken for refresh only; `collection_window` tests that assert no refresh
outside a window flip to "refresh only, no other endpoint"; the fence (5) is unchanged; M02-T07
adds a between-window refresh check. Benefit: the own chain survives long gaps between windows
(inferred: refresh-token lifetime unknown). Sign-in, discovery, setup and telemetry stay
window-only.

## 9. Tests per DoD filter (all in lib unless stated)
- `source_credential_disabled` (T02, plus T04 and T10 parts): no capture or direct option for tokens;
  rendered read SQL never names the source token relation; leftover token requests refused; source
  check never inspects tokens; `setup` admits only the code-exchange result; source-format, unknown
  and other-host envelopes refused before key open; interrupted replace, successor rotation, stale
  and restored own material behave per 1.2; recovery export and restore refuse non-own payloads
  before decrypt; Fleet migration refuses unadmitted material; credential-shaped config keys
  rejected; no variable, acknowledgement or force-style option flips any refusal. T04:
  `source_credential_disabled_backup_*`, `source_credential_disabled_restore_*` for rows 17 and 18.
- `own_login_default` (T02): fresh config selects Legacy, own exchange, no provider URL, no source
  fields; a fresh store is Closed with no collector; exchange result carries `OwnLegacyExchange`.
- `collection_window` (T03; T09 adds `collection_window_egress_*`): every 2.2 and 2.3 refusal; valid
  grant opens or pends; injected clocks stop collection at the deadline with no operator; exchange
  grace then lease release; replayed grant refused; no config or variable moves the ceiling; issuer
  overlap and gap across two hosts; trust reset kills older grants; every Tesla send refused with
  the gate closed, Fleet refused when open, stream cancelled and retries stopped at the deadline;
  supervisor keeps the API up from Closed, Pending and after collector failure.
- `window_resume` (T03): resume to the original deadline; after the deadline one close at the
  deadline; reboot closes; watermark and drift rollbacks close; corrupt state or ledger fails
  closed; crash in Closing completes; consumed grant refused after restart and after restore;
  handback record written; import refused in Pending, Open and Closing, admitted after handback;
  open refused during import. Row-level no gap or duplicate: proposed for M03-T04 `import_seam`
  (2.10). Proposed DoD wording: "...returns to read-only import with a durable handback record;
  row-level catch-up is proven by M03-T04 `import_seam`".
- `refresh_fence` (T04): Legacy and Fleet begun together, exactly one; two handles on one data dir,
  one refresh; begin without the handle's live lease capability, with an expired or foreign lease
  row, or after release refused; an unresolved receipt of either origin blocks the other.
- `refresh_reuse` (T04; T02 adds `refresh_reuse_fleet_*` in `src/auth`): rejected exchange closes the
  receipt terminal, fences the generation and sets `auth_terminal` with no retry; fenced reuse
  refused; both after restart; same for Fleet.
- Bin boundary (T10, manager ruling 4): `tests/cli_admission.rs` runs the built binary (precedent
  `tests/macos_inherited_logs.rs`) with names prefixed by the filters above. Proposed DoD line:
  `cargo test --locked --test cli_admission`. It proves removed flags are rejected by the parser,
  `setup` token input, `migrate` key input, recovery and window verbs refuse with stable codes
  before reading a secret path (path inside a mode-000 directory must yield the policy code, not an
  I/O error) and with zero connections to a counting local endpoint (inferred: endpoints are
  configurable for tests; T10 confirms).

## 10. Split (disjoint files; every change above has one owner)
| task | owner role | hub files |
|---|---|---|
| T02 credentials | codex writer | `src/auth/**` except `src/auth/legacy_auth/wire.rs`, `wire_tests.rs`, `attempt.rs`; `src/runtime/config.rs`; `src/runtime/config/**`; `src/runtime/diagnostics.rs`; `src/import/source_db/**`; `src/lib.rs`; `src/application/main.rs`; `src/application/main/control.rs`; `src/application/main/source_check.rs`; `src/application/main/migration.rs`; `src/application/main/tests.rs`; `src/application/main/n1_cli_report_tests.rs`; `src/platform/macos_launch_agent.rs`; `src/collection/collector/fleet_setup.rs` |
| T03 window core | codex writer | `src/collection/mod.rs`; `src/collection/window.rs`; `src/collection/window/**` (grant, issuer, ledgers, clocks, state, supervisor logic, gate, claim, handback) |
| T04 fence and storage admission | codex writer | `src/collection/collector/authentication.rs`; `src/storage/db.rs`; `src/storage/db/maintenance.rs`; `src/storage/db/legacy_credentials.rs`; `src/storage/db/legacy_credentials/**`; `src/storage/db/fleet_credentials.rs`; `src/storage/db/fleet_credentials/**`; `src/storage/data_recovery.rs`; `src/storage/data_recovery/**` |
| T09 egress gating (new) | codex writer | `src/auth/legacy_auth/wire.rs`; `src/auth/legacy_auth/wire_tests.rs`; `src/auth/legacy_auth/attempt.rs`; `src/api/fleet_api.rs`; `src/api/fleet_api/**`; `src/api/owner_api/legacy_requests.rs`; `src/collection/tesla_stream/session.rs`; `src/collection/tesla_stream/session_tests.rs` |
| T10 operator wiring (new) | codex writer | `src/runtime/mod.rs`; `src/runtime/operator.rs`; `src/runtime/operator/**` (clap tree and admission moved from the bin); `src/application/main/cli.rs` (thin re-export); `src/application/main/dispatch.rs`; `src/application/main/macos_service.rs`; the other `src/application/main/*_tests.rs`; `tests/cli_admission.rs` |
| T08 Mac app | codex writer | `macos/.../HubController.swift`, `ImportSheetController.swift`, `OnboardingWindowController.swift`, `SourceDeploymentFacts.swift`, `SourceDiscovery.swift`, `SourceServerImporter.swift`, `TeslaAuthWindowController.swift`, `Resources/*.lproj/Localizable.strings`; tests `HubControllerEntryTests.swift`, `HubControllerOwnerTests.swift`, `HubControllerPairMatrix.swift`, `HubControllerTests.swift`, `HubLifecycleOwnerSupport.swift`, `OnboardingHubControllerTests.swift`, `SourceDiscoveryHarnessTests.swift` (under `macos/TeslatlasHubApp/TeslatlasHubAppTests/`) |
| T05 docs | terra | `docs/architecture/security-model.md`; `docs/guides/fleet-setup.md`; `docs/guides/collection-paths.md`; `docs/operations/collection-windows.md` (open, issue, trust, stop, rollback, restart, issuer key custody); `docs/releases/release-notes-v1.0.0-beta.1.md`; `provenance-manifest.json` (entries for every new tracked file from T02 to T10) |

Order: T02; then T03 and T04 side by side; then T09 and T10 side by side (both consume T03's gate
and state API); then T08 (needs T10's `setup` and `window status`); then T05; then T06. Interface
rules: T02 leaves the clap structs in `cli.rs` untouched and refuses removed inputs in
`control.rs` and `migration.rs`, so the bin compiles between tasks; T10 removes the flags and keeps
the bin test paths T02 owns compiling by re-exporting the lib parser under the old names; T04
calls T02's `own_envelope_admit`; T10 calls T03 for import admission at `dispatch.rs` before
`migrate` and restore. Milestone list changes: T02 gains the bin and storage-adjacent files above
and loses `wire.rs`, `wire_tests.rs`, `attempt.rs`; T03 drops `src/runtime/config.rs`,
`src/application/main/window.rs`, `cli.rs`, `dispatch.rs` (to T10); T04 gains `db.rs` and
`data_recovery`; T05 gains the release note and the manifest (T05 verify adds
`python3 scripts/verify-provenance.py`, inferred to be the manifest check).
