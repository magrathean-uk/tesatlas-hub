## RESULT REV-M02-T02
status: done
summary: verdict: changes-required
  reviewed: c5729de
  Six blocking findings. Returned inline because the enforced read-only sandbox prevents writing findings.md.
changes: none
verification: PASS - frozen HEAD, clean tree and requested diff inspected; no builds or tests run. FAIL - clean-development doctor: lifecycle lock ownership.
risks: Internal free space is 30 GB, below the configured 40 GB threshold; no storage repairs made.
questions_for_g: none

### Findings

Paths below are relative to `/Volumes/4TB/dev/worktrees/hub/M02-T02`. Findings are based on source inspection.

1. **Blocking: supplied Fleet credentials remain admissible.** `src/auth/credential_vault.rs:102` accepts every `FleetOauth`/Hub row, although that origin also labels supplied tokens.
   Call chain: public `persist_fleet_setup_credentials` (`src/auth/fleet_credentials.rs:140`) -> `fleet_supplied` (`credential_vault/types.rs:162`) -> `store_supplied_entry` -> admitted `vault.load` -> `FleetAuthManager::from_vault` (`fleet_credentials.rs:439`) -> bearer use (`:558`) or refresh request (`:345`). Existing supplied Fleet rows survive upgrade with this accepted label; the public persistence bridge also remains available in debug/interop builds.
   Required fix: make the raw-token bridge refuse and reject existing supplied/migrated Fleet material. Follow T01's Fleet refusal until authenticated own-exchange provenance distinguishes it.

2. **Blocking: own-login fixture seeding is included in release builds with `interop-fixture`.** `src/auth/credential_vault/types.rs:153` uses `any(test, debug_assertions, feature = "interop-fixture")`.
   Call chain: public `seed_owner_pair_for_test` (`src/auth/credential_sign_in/manager_fixture.rs:11`, exported at `credential_sign_in.rs:48`) -> `own_login_fixture` -> `store_supplied_entry` (`credential_vault.rs:708`) -> manufactured sign-in binding (`:713`) -> stored `HubLogin` pair -> normal admitted Legacy load. Arbitrary supplied source bytes can acquire accepted provenance without an exchange.
   Required fix: exclude the constructor, export and seeding store path from every release configuration, including `interop-fixture`.

3. **Blocking: opening the vault still decrypts and stores pre-upgrade source pairs.** The new admission check at `src/auth/credential_vault.rs:468` runs after vault-opening work.
   Call chain: bootstrap, history migration or runtime -> `open_unregistered` -> keyring load (`:363`) -> `phase_b` (`:385`) -> `run_phase_b` (`src/auth/credential_migration.rs:770`) -> `convert_slot` (`:456`) -> source-key read (`:308`) -> source-pair decryption (`:462`) -> sealing and migration commit (`:510`, `:794`). The production store floor remains 78.
   Required fix: refuse pre-upgrade source material before key reads, decryption or conversion. Owner rows subsequently receive `unknown_origin`, preventing normal use, but the prohibited reads and storage have already happened.

4. **Blocking: rotation bypasses origin admission.** `src/auth/credential_vault.rs:643` collects every stored pair without checking its origin.
   Call chain: `rotate_credential_key` (`credential_sign_in/control.rs:56`), automatic reservation rotation or interrupted-rotation recovery -> `rotate_locked` -> `Self::decrypt` (`credential_vault.rs:663`) -> seal (`:670`) -> `reseal_credential_pairs` (`:679`).
   Required fix: exclude refused rows before decryption and re-sealing. Rotation preserves their origin, so this does not independently make them usable by a manager; it still reads and stores source credentials.

5. **Blocking: recovery still accepts the pre-upgrade owner key and decrypts source rows.** `src/auth/credential_recovery.rs:973` refuses legacy members only above floor 78, which is not the current production floor.
   Call chain: restore CLI (`src/application/main/dispatch.rs:1163`) -> `restore_credentials_from_entry` -> vault restore -> bundle decode (`credential_recovery.rs:964`) -> `match_pending_slots` -> source-pair decryption (`:923`) -> publication of `pre-upgrade-owner-api.key` (`:810`, `:850`).
   Required fix: reject legacy recovery formats/members before credential decryption or key publication. This does not independently turn an unknown-origin Owner pair into an admitted login, but it retains forbidden source-key and source-pair processing.

6. **Blocking: setup refuses after database access, and token-stdin setup reads the source pair first.** `src/application/main/dispatch.rs:797` initialises the database before either raw-token setup branch refuses.
   Call chain: `run` -> `HubStore::initialize` -> `Setup.tokens_stdin` -> `read_bounded_migration_secret(stdin)` (`:830`) -> refusing decoder (`:831`). File-based setup and `setup-fleet` likewise reach database initialisation before their refusal shims.
   Required fix: reject these command forms in the early preflight, before database initialisation or stdin reads. The added CLI tests call helpers rather than exercising this dispatcher ordering.

Host-id binding alone showed no source-origin relabelling path: origin and owner are envelope-bound. Recovery and rotation remain blocking for the concrete reads/storage above. No copied/adapted-code indicators or new third-party attribution markers were found in the reviewed additions; no TeslaMate source was opened.
