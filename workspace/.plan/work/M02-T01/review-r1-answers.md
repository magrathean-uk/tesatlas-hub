# M02-T01 round-1 review answers (review `.plan/work/REV-M02-T01/result.md`; sheet `design.md`)

Claim check
- R1 atomic replace cited test-only `:103`: fixed at design.md:45 (production protocol `src/auth/legacy_owner_credentials.rs:133`; provenance rides inside the envelope, so the protocol carries it unchanged, design.md:42-56).
- R2 `:146` is persistence, not load: fixed at design.md:73 (row 9, persistence validation) and design.md:74 (row 10, load boundaries `:202`, `:249`, `:260`).
- R3 `:178` and fleet `:617` are removal, not settlement: fixed at design.md:78 (row 14, own-credential removal kept) and design.md:77 (row 13, v51-to-v52 binding deleted separately).
- R4 Mac CLI argument built at `HubController.swift:3683`: fixed at design.md:86 (row 22) and design.md:267-274 (T08).

Missed paths
- R5 `reader/connection.rs:11` carrier and `:40` SQL: fixed at design.md:67 (row 3, explicit deletion).
- R6 diagnostics `:348`/`:380`, `dispatch.rs:512`, `macos_launch_agent.rs:403`: fixed at design.md:76 (row 12) with admission before key open (design.md:74) and before row selection in the loaders (design.md:75).
- R7 recovery export `credential_recovery.rs:123`: fixed at design.md:80 (row 16, export admits own-envelope material of this host before key access; T02 now owns `credential_recovery*`, design.md:326).
- R8 backup `maintenance.rs:470` and restore `data_recovery.rs:396`: fixed at design.md:81-82 (rows 17, 18; T04) and tests design.md:293-294.
- R9 manual and guided key imports in the Mac app: fixed at design.md:86 and design.md:267-274 (T08 keeps history-only import working).
- R10 own exchange in `TeslaAuthWindowController.swift:326` and stdin hand-off `HubController.swift:4150`: fixed at design.md:24-41 (code exchange moves into the Hub; only its response gains provenance).
- R11 Fleet setup raw tokens `fleet_setup.rs:216`, `:251`, `:301`, telemetry `:120`, `:139`, `:165`, `terrain.rs:656`: fixed at design.md:85 (row 21) and design.md:210-221 (egress gate covers every send).
- R12 Fleet migration trigger `dispatch.rs:620`: fixed at design.md:79 (row 15, refuses without decrypting or minting provenance; `fleet_credentials.rs:1032`).
- R13 negative coverage and SSH discovery script: fixed at design.md:87 (recorded) and design.md:268-269 (allow-list script, never the whole environment).

Bypasses
- R14 generic token admission stamped as own: fixed at design.md:30-35 (no production token input; only the Hub's own code-exchange response is persisted as `OwnLegacyExchange`).
- R15 stamp publication, rotation, crash: fixed at design.md:42-56 (provenance is the envelope header and AEAD associated data; single write; rotation keeps chain id; stale and restored material handled by fences); tests design.md:289-290.
- R16 recovery decrypts before load check: fixed at design.md:80 (admission before `:230` decrypt and `:264` publish; legacy payloads refused unopened).
- R17 raw store loaders: fixed at design.md:75 (row 11, T04 loaders return no unadmitted row) using T02's header check (design.md:49).
- R18 any non-empty approver: fixed at design.md:97, :115 and :124 (approver exactly `G` at issuer and Hub; ledger match carried by the signature, design.md:128-130; manager ruling 2).
- R19 wall-clock rollback tolerance: fixed at design.md:150-158 (sleep-counting monotonic deadline, boot id, persisted watermark, drift check) and design.md:178-185 (reboot closes).
- R20 lost ledger re-admits a consumed grant: fixed at design.md:145-148 (consumption synced before Open; missing or broken ledger fails closed; trust reset kills older grants).
- R21 send-boundary races at expiry: fixed at design.md:160-167 and design.md:210-221 (permit per send, cancellable stream permits, retries need new permits, Closing keeps authority until the exchange settles or fences).
- R22 supervisor stops the API when the collector ends (`macos_service.rs:430`): fixed at design.md:169-176 (window supervisor; API up from Closed or Pending; restarts inside the window).
- R23 two hosts with overlapping valid grants: fixed at design.md:101-118 and design.md:262-265 (signed single-host grants; single issuer on this Mac refuses overlap plus `GRANT_GAP`; manager ruling 1, no live lease).
- R24 cross-origin unresolved receipts: fixed at design.md:227-233 (both origins' started receipts as the active exclusion; consumed-input fences kept separate).
- R25 no retained lease capability (`src/storage/db.rs:350`): fixed at design.md:233-238 (capability registered on the acquiring store handle, matched to the lease row in the begin transaction; T04 owns `db.rs`).
- R26 import allowed during Closing: fixed at design.md:186-192 (import only in Closed after synced handback, under a shared window lock; open refused during import).
- R27 coverage and monotonic ids do not define dedup: fixed at design.md:192-197 (per-table seam rules for positions, drives and charges crossing either edge, cursor in the same transaction) with the row-level assertion proposed for M03-T04 (manager ruling 6).

Clean-room
- R28 no change required: none needed; the revised sheet still quotes no code (design.md:5-6).

Split
- R29 `control.rs`, `source_check.rs`, `macos_service.rs` unowned: fixed at design.md:326 (T02: `control.rs`, `source_check.rs`) and design.md:330 (T10: `macos_service.rs`).
- R30 rename touches `src/lib.rs:25`, `src/application/main.rs:69`; `db.rs`; manifest: fixed at design.md:72 (no rename) with `lib.rs` and `main.rs` owned by T02 (design.md:326), `db.rs` by T04 (design.md:328), `provenance-manifest.json` by T05 (design.md:332).
- R31 collection setup, recovery, restore and macOS unowned; T04 stop rule: fixed at design.md:323-344 (`fleet_setup.rs` and recovery to T02, backup and restore to T04, Mac to T08; Fleet auth-side re-login owned by T02 with `refresh_reuse_fleet_*` tests, design.md:312-314; stop rule removed).
- R32 `window_resume` asserts metadata only; replay, clock, Closing races, cross-host: fixed at design.md:302-308 (replay, clock, Closing and import races) and design.md:296-301 (cross-host issuer tests); row-level assertion moved to M03-T04 with proposed DoD wording at design.md:306-308, pending the manager's ruling.

Risks
- R33 bin-target tests: fixed at design.md:315-321 (parser and admission move into lib `src/runtime/operator/**`, T10; bin acceptance `cargo test --locked --test cli_admission` proves refusal before secret reads and network).
- R34 release note `docs/releases/release-notes-v1.0.0-beta.1.md:40`: fixed at design.md:248 and design.md:332 (added to T05; `docs/releases` stays in the search).
- R35 SSH source key blocks acceptance: fixed at design.md:267-274 (T08 before T06, design.md:334-335).
