# M02-T01 Token guard and collection windows - design sheet

Basis: hub@fdf932b. Paths are relative to the hub root unless they start with `.plan/` (workspace)
or `macos/` (hub AppKit app). Facts carry `path:line`; "inferred" marks inference. This sheet is
the clean-room interface for the T02 to T04 writers: behaviour, states, names and interfaces only.
It quotes no code. Proposed names are neutral (no source-project name, per `.plan/ARCHITECTURE.md`
Conventions, Naming).

## 0. The rule
The Hub collects and refreshes only with its own Tesla login, only on the host a G-approved window
names, only while that window is open and the Hub process holds the collector lease, and only one
refresh at a time across Legacy and Fleet. It never reads, stores, loads, uses or refreshes the
source application's credential, and no flag, setting, confirmation, environment variable or
restore can change that. Outside a window the Hub sends no Tesla traffic and keeps history current
by read-only import (DEC-001, DEC-002 in `.plan/DECISIONS.md`).

Terms. *Source credential*: anything the source application holds for Tesla access - its token rows,
their ciphertexts, its encryption key, or a pair decrypted from them. *Own credential*: a pair the
Hub obtained through its own sign-in (Legacy, Tesla auth mode) or the owner's own Fleet grant.

## 1. Credential origins
### 1.1 Allowed origins
| origin (proposed name) | entry today | after T02 |
|---|---|---|
| `OwnLegacyLogin` | `setup` with own token files or stdin JSON (`src/application/main/cli.rs:359-385`), persisted under a fresh random key (`src/application/main/control.rs:160-172`, `src/auth/legacy_owner_credentials.rs:30`, `:139`); `migrate` fresh-token branch (`src/application/main/migration.rs:395-403`) | allowed, stamped |
| `OwnFleetGrant` | `setup-fleet` bounded stdin JSON (`cli.rs:388-398`) | stored and stamped; parked for this plan: windows accept Legacy only (DEC-001) |

Provider mode (`token_url`, `src/runtime/config.rs:1072-1090`; `AuthMode::Provider`,
`src/auth/legacy_auth/endpoint.rs:41-47`) is backlogged by DEC-001; a window grant refuses it.

**Origin stamp (new, T02).** A small record persisted beside the Hub key file in the data dir (mode
0600, atomic replace in the manner of `src/auth/legacy_owner_credentials.rs:103-124`) holding: origin
kind, host id, credential generation, created time. Only the own-origin persist paths write it.
Every load of a pair checks the stamp before any decrypt or network use: Legacy loads
(`src/auth/legacy_owner_credentials.rs:146`, `src/auth/legacy_auth/effective.rs:117`,
`src/auth/credentials.rs:944`, `:1686`) and Fleet loads (`src/auth/fleet_credentials.rs:271`,
`:307`, `:608`, `:1024-1078`). Missing stamp, unknown kind or another host's id is refused
(`unknown_origin`, `host_mismatch`) and surfaces re-login needed. Effect: a pre-M02 store holding a
migrated source pair, a restored recovery file and a store copied from the other host all fail closed.

**Host id (new, T02).** One lib function returns a stable opaque host id (digest of the macOS
platform UUID; inferred readable without privilege, and distinct in the macOS 13 guest). Tests
inject it. T03 uses the same function for grant host binding.

### 1.2 Every source-credential entry point today and its refusal
| # | path | today | after M02 (task) |
|---|---|---|---|
| 1 | import capture, one session: `src/import/source_db/reader/capture.rs:203`, `:258-259` | reads token ciphertexts when asked | capture API has no token option; token SQL removed (T02) |
| 2 | import capture, parallel: `capture.rs:303`, `:389-390` | same | same (T02) |
| 3 | direct capture: `src/import/source_db/direct.rs:121`, `:170-295`, `:424-426` | token field and flag | field and flag removed (T02) |
| 4 | token SQL and validation: `src/import/source_db/reader/credentials.rs:7-17`, `:37-40`, `:63-87`, `:99-118` | exact token queries | deleted; no source token relation is ever named in read SQL (T02) |
| 5 | importer plumbing: `src/import/source_db/importer.rs:533-608`, `:747-774`, `:782-804`, `:872-911`, `:1061-1175`, `:1335`, `:1460` | carries ciphertexts to migrate | removed; any remaining request for tokens returns `source_credential_disabled` (T02) |
| 6 | source check: `src/import/source_db/reader/diagnostics.rs:336`, `:404-405`; report fields `src/application/main/source_check.rs:98-99`, `:206`; opt-out flag `cli.rs:419-420` | inspects token pair unless `--history-only` | lib never inspects (T02); bin drops the flag and fields (T03) |
| 7 | `migrate` with source key: help `cli.rs:488`, key file `cli.rs:507-511`; `migration.rs:274-281`, `:353-359`, `:378-393`, `:490-508`; persist with the source key as Hub key `control.rs:182` | decrypts captured ciphertext with the source key and stores it | lib refuses capture, so the branch fails closed at T02; T02 adds a lib credential-input policy (own token files or none); T03 removes flag, branch and the with-credentials scope |
| 8 | envelope with an external key: `src/auth/source_token_envelope.rs:3-8`, `:37`, `:53`, `:102` | decrypts source ciphertext | kept only as the Hub's own at-rest format, renamed neutrally; no API accepts a key that is not the Hub's own key file (T02). Inferred: the Hub reuses the source envelope format for its own storage, so key provenance, not format, is the boundary |
| 9 | source-key settlement: `src/auth/legacy_owner_credentials.rs:178-181`, `:205-284`; `src/storage/db/fleet_credentials.rs:617`; `src/storage/db/legacy_credentials.rs:113-135` (v51-to-v52 bind) | settles source key generations | auth side removed or refuses (T02); storage helpers deleted once unused (T04) |
| 10 | runtime load | loads any stored pair | stamp check (1.1) (T02) |
| 11 | restore: `restore-recovery-credentials` `cli.rs:591`; `src/auth/credential_recovery.rs:1-4`, `:127-160`, `:230-290`; data restore keeps the token row without the key (`src/storage/data_recovery/tests.rs:874-880`) | restores key material | `credential_recovery*` is outside T02; refusal at load covers it: no valid stamp for this host means re-login (T02) |
| 12 | config: `deny_unknown_fields` (`config.rs:1072-1073`); import source holds URL and import key only (`config.rs:1696-1715`) | no credential key exists | stays so; test that credential-shaped keys are rejected (T02) |
| 13 | environment: only a test hook (`src/auth/legacy_auth.rs:60`) | none | test that no variable changes origin policy (T02) |
| 14 | Mac app: `macos/TeslatlasHubApp/TeslatlasHubApp/SourceDiscovery.swift:79`, `:94` reads the source key over SSH; `SourceServerImporter.swift:100`, `:517` passes it to `migrate` | live | outside T02-T04 files; the CLI refuses after T03; needs a Mac task (risk) |
| 15 | source tokens pasted into `setup` | indistinguishable | undetectable without reading the source token row, which is forbidden; procedural control: G signs in afresh (new chain) |

Refusal text, everywhere: source credentials are disabled; sign in with the Hub's own login. No
`--force`, acknowledgement, confirmation, setting or variable bypasses it.

## 2. Window grant
### 2.1 Grant artefact
A bounded JSON file (4 KiB max, owner-only), presented by a local operator command.
| field | rule |
|---|---|
| `grant_id` | UUID; single use |
| `host_id` | must equal this host's id (1.1) |
| `provider` | `legacy` only in this plan |
| `starts_at` | UTC instant; may be past (window opens at open time) or future (Pending) |
| `expires_at` | UTC hard expiry; after `starts_at`; after now at open |
| length | `expires_at - starts_at` at most the ceiling (2.2) |
| `approver` | required, non-empty; recorded; plan receipts require `G` |
| `reason` | required, at most 200 characters, no secrets |
| `approval_ref` | optional plan reference; recorded |

Open refuses unless all hold, plus: own credential present with a valid stamp; no window Open or
Pending; lease and host claim acquirable (4); clock valid (`src/auth/legacy_auth/state.rs:674`).
The approver is recorded, not cryptographically verified (inferred limitation); the ledger keeps the
grant's digest so a receipt can match it to G's approval.

CLI (proposed, T03): `window open --grant FILE`, `window status`, `window close`. No extend verb.

### 2.2 Code ceiling (proposed: 4 hours)
`WINDOW_CEILING` is a compile-time constant in the window module; no config key, flag or variable.
Reasons: it covers the M04-T04 journey (one drive, one charge session or its useful part, sleep
onset, the S2b idle sample); it bounds each window to at most about one managed refresh (inferred:
Owner API access tokens live about 8 h), which makes M02-T07 predictable; longer work needs a fresh
grant after close. G confirms the value at the first window gate (M02-T07); changing it is a
reviewed code change.

### 2.3 States
Closed -> Pending(grant) when now < `starts_at` -> Open(grant, opened_at) -> Closing(reason) ->
Closed(record). A refusal never changes state. Close reasons: `expired`, `operator_close`,
`relogin_needed`, `owner_api_refused`, `clock_invalid`, `host_changed`.

### 2.4 Persistence
Window state file in the data dir: current state plus `last_seen_wall` (updated at each recheck);
atomic replace with file and directory sync; mode 0600. Window ledger beside it: append-only JSON
lines, one per open, resume and close (grant id and digest, instants, reason, coverage). No token,
VIN or coordinate in either. Files, not SQLite, because `src/storage/**` is not T03's (inferred
acceptable). A restore that brings no state file yields Closed; a lost ledger re-admits a consumed
grant only until its own expiry and only on its host.

### 2.5 Automatic stop
A window supervisor in `serve` wraps the collector start (`src/application/main/dispatch.rs:813`
collector gate, `:841-848` collector future and its shutdown). It sleeps to the deadline and wakes
every 60 s (`CLOCK_RECHECK_SECONDS`, `src/auth/legacy_auth/state.rs:36`) to recheck wall time,
because Mac sleep pauses monotonic timers (inferred). At expiry: no new Tesla request is scheduled;
collector shutdown is signalled; an in-flight token exchange may finish for at most
`EXCHANGE_WAIT_AT_MOST` (60 s, `src/auth/legacy_auth/schedule.rs:96`) so a rotated pair is persisted
rather than lost; the lease is released (`src/storage/db/maintenance.rs:944`); Closed(expired) and the
handback record are written. The API keeps serving; no operator is needed; the process need not exit.
`observe` (`dispatch.rs:887`) also needs an open window and is capped at the time left.

### 2.6 No silent extension
No extend verb; a consumed grant never reopens; a new grant is accepted only from Closed; restart
never resets the deadline; config reload cannot touch it.

### 2.7 Restart
At start the Hub reads the state file. Open or Pending, same host, now < `expires_at`, clock valid,
stamped own credential: resume until the original `expires_at` and log `resumed`; the lease is taken
again. Now at or past `expires_at`: close once with reason `expired` and `closed_at = expires_at`;
stay stopped. Wall time earlier than `last_seen_wall` by more than 120 s: close `clock_invalid`.
Unreadable or corrupt state: Closed plus a ledger line; never Open. A crash in Closing completes the
close at start (idempotent).

### 2.8 Handback to read-only import
Close writes the handback record: grant id, effective `opened_at`, `closed_at`, reason, and coverage
= the open interval minus collector gaps already recorded (`collector gaps` verbs, `cli.rs:324-333`).
After close the mode is read-only import and no Tesla traffic leaves the Hub. Catch-up happens at the
next G-approved dump import (DEC-002). Seam rule for M03-T04: source rows inside a coverage span are
skipped where the Hub holds its own rows; rows outside coverage, including network-loss gaps, are
imported; the import cursor advances monotonically on source ids, so nothing imports twice. Import
refuses while a window is Open or Pending. The history-only guard (`migration.rs:67-77`) changes from
"collector disabled in config" to "no window Open or Pending" (T03).

## 3. Failure states
| state | trigger | operator sees | Hub does |
|---|---|---|---|
| refused | any 2.1 check fails | `window open` exits non-zero with a stable reason code; status unchanged | nothing; no state change, no network |
| expired | `expires_at` reached, running or at restart | status: window expired at T, collection stopped, read-only import | 2.5 stop; ledger close; handback |
| re-login needed | refresh rejected (invalid grant or 401 on exchange), reused or fenced input generation (`src/storage/db/legacy_credentials.rs:470`; `src/auth/fleet_credentials.rs:394-398`, `:782-825`), or stamp failure | status: re-login needed, window closed `relogin_needed` | stops all refresh and Tesla traffic, persists the state (account `auth_terminal`, `src/collection/collector/authentication.rs:1375-1381`); never retries; survives restart; recovery is a fresh own sign-in, then a new grant |
| Owner API refused | as MASTER_PLAN row (`.plan/archive/MASTER_PLAN.md:358`) | its own state, not a credential failure | closes `owner_api_refused`; never enables polling |
| network loss in window | requests fail | status: open, offline since T | backoff (`config.rs:288`); gap recorded; due refresh retried only while open; expiry still by wall clock; the uncovered span is filled by import after handback |
| clock invalid | wall clock jumps back, or invalid (`state.rs:674`) | status: clock invalid, window closed | fails closed |

## 4. One collector across this Mac and the macOS 13 guest
1. Process: data-dir lock (`src/platform/user_lifetime_lock.rs:3`, `:74`).
2. Store: singleton supervised collector lease (`src/storage/db/maintenance.rs:863-955`).
3. Host (new, T03): a host-wide collector claim, an exclusive non-blocking lock on one fixed per-user
   path independent of the data dir, held while Open; a second Hub with another data dir on the same
   host is refused `collector_busy`.
4. Across hosts: the grant names one host; the own credential is stamped to its host, so each Hub
   install signs in separately and a copied pair is refused. Code cannot see the other host
   (inferred), so non-overlap is checked when a grant is approved (both hosts' ledgers) and in the
   receipt (M08-T03 already requires the Mac collector stopped). Not proposed: a claim file on a
   shared virtiofs folder (experimental; lock semantics over virtiofs unknown).
A second collector is refused at open with `collector_busy` (1 to 3) or `host_mismatch` (4).

## 5. One refresh fence
**Rule.** A refresh begins only in the process holding the live collector lease, only while no
refresh of either origin is unresolved in the store, and only for an input generation never fenced
before. The lease exists only while the collector runs and the collector runs only inside a window,
so refresh is window-bound without T04 depending on T03.

**Mechanism (T04).** `begin_legacy_refresh` (`src/storage/db/legacy_credentials.rs:176`) and
`begin_fleet_refresh` (`src/storage/db/fleet_credentials.rs:233`) each check, in the same immediate
transaction, both `legacy_refresh_input_fences` (`src/storage/db/schema_floor.sql:513`) and
`fleet_refresh_input_fences` (`:647`) plus Legacy started receipts (`legacy_credentials.rs:788`), and
require this process's live lease (held state kept by `maintenance.rs`). Signatures stay unchanged;
the call sites (`src/auth/credentials.rs:330`, `src/auth/fleet_credentials.rs:808`) are T02 files.
Today the two fences are separate with no cross-origin check (inferred from the separate tables and
begin paths): STO-17 (`.plan/archive/MASTER_PLAN.md:413`).

**Reconciliation and contradictions met.**
| source | says | verdict |
|---|---|---|
| `docs/architecture/security-model.md:19` | resident collector is the sole refresh owner | partial contradiction: implies the Hub owns the account's only chain; becomes "the lease holder refreshes only the Hub's own grant, inside a window" (T05). The DoD grep pattern `sole owner` does not match this wording |
| `docs/guides/collection-paths.md:37` | Hub reads the source token during migration | contradicts DEC-001; delete (T05) |
| `collection-paths.md:38` | Hub refreshes automatically | contradicts: only inside windows (T05) |
| `collection-paths.md:42` | run only one logger | reconciled: separate chains; one Hub collector (T05) |
| `src/auth/credentials.rs:3` | Hub owns one encrypted source pair (names the source project) | contradicts; doc becomes the Hub's own pair (T02) |
| `src/runtime/config.rs:645-648` | default provider Legacy | consistent (own-login default) |
| `config.rs:1088` | managed Legacy auth on by default | consistent only under the fence |
| `migration.rs:67-77` | history-only import needs collection off in config | contradicts the window model (T03) |
| MASTER_PLAN `:372` | stop the source before ownership; never two refresh owners | superseded for the beta by DEC-001; "never two owners" holds per chain |
| MASTER_PLAN `:373` | importing the source token is an explicit option | contradicts DEC-001; superseded (archive frozen) |
| MASTER_PLAN `:413` | one fence, STO-17 | consistent; this is T04 |
| MASTER_PLAN `:447`, `:468` | source stays refresh owner | consistent: of its own chain |
| MASTER_PLAN `:448` | Hub's first managed refresh on its own grant; Fleet gateway grants never refreshed | consistent; windows are Legacy-only |
| MASTER_PLAN `:504` | G2-4 handover, `tokens.updated_at` quiescence | backlogged by DEC-001 |
| `docs/releases/release-notes-v1.0.0-beta.1.md:40` | run only one owner of a refresh token | matches the M02 DoD doc grep but is outside T05's files: T05 verify fails as written |
| `docs/releases/release-notes-2026.36.1.md:57` | exclusive refresh ownership at cutover | historical note; same ruling as above |
| M02 DoD, `cargo test --lib` | CLI refusal | `src/application/main.rs` is the bin (`Cargo.toml:20-22`); bin tests never run under `--lib`, so every DoD test sits in a lib module and the CLI stays thin wiring |
| M02 DoD `window_resume` | catch-up with no gap or duplicate | overlaps M03-T04 `import_seam` (runs after M02-T03); T03 proves the seam record and mode, M03-T04 the rows |

## 6. Tests per DoD filter
Each test name starts with its filter (for example `window_resume_after_expiry_stays_stopped`). All
sit in lib modules.
- `source_credential_disabled` (T02): capture and direct import expose no token option and the
  rendered read SQL never names the source token relation; any leftover token request returns the
  refusal; source check never inspects tokens; the migrate credential-input policy refuses a source
  key and accepts own token files or none; a stored pair without a stamp, with an unknown kind or
  another host's id is refused before decrypt and yields re-login needed; a restored recovery pair
  without a stamp is refused; credential-shaped config keys are rejected; no environment variable,
  acknowledgement or force-style option flips any refusal (table test over every option).
- `own_login_default` (T02): a fresh config selects Legacy, Tesla auth mode, no provider URL, no
  source fields; a fresh store gives collection off; own setup writes a stamp of kind
  `OwnLegacyLogin` for this host; status reports the own login with collection off.
- `collection_window` (T03): open refused without a grant, over the ceiling, with expiry not after
  start or already past, for another host, for a reused grant id, for provider mode, without a
  stamped own credential, while another window is Open or Pending, with the claim held; a valid
  grant opens (or pends until `starts_at`); with a manual clock the window stops at expiry with no
  operator action; an in-flight exchange is allowed at most 60 s then the lease is released; a
  second grant is refused while open; the ceiling has no config or variable override.
- `window_resume` (T03): restart inside resumes until the original expiry; restart after expiry stays
  stopped and records one close with `closed_at = expires_at`; wall clock moved back closes
  `clock_invalid`; corrupt state yields Closed; a crash in Closing completes at start; a consumed
  grant is refused after restart; close writes the handback record with coverage minus gaps; after
  close the mode is read-only import, import is refused while Open or Pending, and the history-only
  guard follows window state.
- `refresh_fence` (T04): a Legacy and a Fleet refresh started together: exactly one begins; two store
  handles on one data dir: one refresh; begin without this process's live lease is refused; after a
  lease is released no refresh begins; an unresolved refresh of one origin blocks the other until it
  resolves or is cancelled.
- `refresh_reuse` (T04): a rejected exchange closes the receipt terminal, fences the input generation
  and leaves the account in re-login (`auth_terminal`) with no retry; reuse of a fenced generation is
  refused; both hold after restart; the same for Fleet.

## 7. Split and file lists (disjoint)
| task | hub files | publishes or consumes |
|---|---|---|
| T02 credentials | `src/auth/**` except `src/auth/credential_recovery.rs` and `src/auth/credential_recovery/**`; `src/runtime/config.rs`; `src/runtime/config/**`; `src/import/source_db/**` | publishes the host id function, the stamp check and the migrate credential-input policy |
| T03 windows | `src/collection/window.rs`; `src/collection/window/**`; `src/collection/mod.rs` (register the module only); `src/application/main/cli.rs`; `src/application/main/dispatch.rs`; `src/application/main/migration.rs` | consumes the host id and stamp check; removes the dead `migrate` key flag and branch and the source-check flag; window gate and supervisor in `serve` and `observe` |
| T04 fence | `src/collection/collector/authentication.rs`; `src/storage/db/legacy_credentials.rs`; `src/storage/db/fleet_credentials.rs`; `src/storage/db/maintenance.rs`; new test modules `src/storage/db/legacy_credentials/**`, `src/storage/db/fleet_credentials/**` | consumes nothing from T03; keeps begin signatures |

Changes from the milestone lists: T03 drops `src/runtime/config.rs` (the ceiling is a constant, not
config) and `src/application/main/window.rs` (wiring lives in `dispatch.rs`), and adds
`src/collection/mod.rs` and `src/application/main/migration.rs` (owned by hub-import; no other open
task holds it). Order: T02 first; T03 and T04 may run side by side after T02 is admitted. If T04 needs
an `src/auth/**` change to surface Fleet re-login, it stops and reports rather than editing T02 files.
