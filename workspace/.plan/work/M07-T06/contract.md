# App v7 H1 frozen wire contract (M07-T06)

- Status: frozen for App v7 H1 under DEC-005 (G ruling, 9 November 2026, Option A).
- Hub commit: `1a5eeb8042d111ac9bf65a1225950d70d0abcb91` (`1a5eeb8`, hub `main` after M07-T02, reviewed by REV-M07-T02 with verdict approve).
- Paths are relative to `hub/` unless prefixed `ws:` (workspace root). Every file:line refers to the recorded commit. No code is quoted; rules are paraphrased and cited.
- Audience: the App team. This document adds no App code and no Hub change.

## 1. Profile ids and revisions

| Profile | H1 role | Status at the commit | Evidence |
|---|---|---|---|
| `hub-http-v1@1.3.0` | frozen; the App binds to it | served | `protocol/profiles/hub-http-v1/1.3.0/profile.json:508` (id), `:506` (previous `1.2.0`), `:992` (status); discovery names it: `src/api/server.rs:106`, `:1477` |
| `hub-sync-v1@1.4.0` | frozen; the App selects it for sync | served | `protocol/profiles/hub-sync-v1/1.4.0/profile.json:29` (id), `:27`-`:28` (previous `1.3.0`, pinned by digest), `:38` (status); selector constant `src/api/server/hub_sync_v1.rs:12`, selection `:209-223` |
| `hub-sync-v1@1.3.0` | inherited by 1.4.0 only (schema 2.2 snapshot, no-op, signing keys, error body); the App does not select it | served | `protocol/profiles/hub-sync-v1/1.3.0/profile.json:78`; constant `src/api/server.rs:101` |
| `hub-http-v1@1.2.0` | not used; retired as an advertised revision, keys survive as 1.3.0 deprecated aliases | frozen bytes still say `served` | `protocol/docs/reference/verification.md:18`; aliases `protocol/profiles/hub-http-v1/1.3.0/profile.json:230` |
| `hub-sync-v1@1.5.0` | not in H1; candidate, not served | candidate | `protocol/profiles/hub-sync-v1/1.5.0/profile.json:263`; any selector value other than exact 1.3.0 or 1.4.0 is unsupported (`src/api/server/hub_sync_v1.rs:209-223`) |

Wire facts the App relies on:
- Discovery `GET /.well-known/teslatlas-hub` carries `profile` = `hub-http-v1@1.3.0` (`src/api/server.rs:1477`); the schema allows any `hub-http-v1@1.x.y` (`protocol/profiles/hub-http-v1/1.3.0/discovery.schema.json:82-85`). The product `version` member is not a wire revision (`protocol/docs/reference/versioning.md:20-23`).
- Sync 1.4.0 bootstrap: `GET /v1/vehicles/{vehicle_id}/sync/manifest` with exactly one `x-teslatlas-sync-profile: hub-sync-v1@1.4.0` and exactly one `x-teslatlas-supported-schemas: 2.1,2.2` (`protocol/profiles/hub-sync-v1/1.4.0/profile.json:3`; `src/api/server/hub_sync_v1.rs:217-220`; dispatch `src/api/server.rs:1825-1835`). Success is only a signed schema 2.2 PhysicalV3 snapshot; with no such head the Hub returns an empty 406 no-store (`protocol/profiles/hub-sync-v1/1.4.0/profile.json:2`; `src/api/server/hub_sync_v1.rs:1026-1031`).
- Sync 1.4.0 changes-since: `POST /v1/vehicles/{vehicle_id}/sync/changes-since`; the body must list exactly `teslatlas-physical-v3-delta-v1` in `accepted_changed_set_formats` (`protocol/profiles/hub-sync-v1/1.4.0/profile.json:11`; `src/api/server/hub_sync_v1.rs:13`, `:354-366`, `:450`). Request at most 8192 bytes, signed control responses at most 2097152 bytes (`profile.json:24`, `:17`).
- Signing keys: `/v1/vehicles/{vehicle_id}/sync/signing-keys` returns `profile_id` `hub-sync-v1@1.3.0` for every sync revision, and the 1.4.0 key schema validates exactly that document (`protocol/profiles/hub-sync-v1/1.4.0/profile.json:31`; `src/api/server.rs:2017-2035`). This is the M07-T01 item 3 fix, verified by REV-M07-T02.
- Signatures: Ed25519 over RFC 8785 canonical JSON without `signature` (`protocol/profiles/hub-sync-v1/1.4.0/profile.json:30`).

## 2. Conformance fixtures the App must pass

A profile is bound to the bytes of its directory by its `SHA256SUMS`; a changed byte is a new profile (`protocol/docs/reference/versioning.md:49-54`). The App passes:
- Set A, every file of `hub-http-v1@1.3.0`: positive examples parse and validate against the schema named in `profile.json` member `examples` (`protocol/profiles/hub-http-v1/1.3.0/profile.json:334-354`); `cases.json` cases give the expected status and error.
- Set B, every file of `hub-sync-v1@1.4.0`: `cases.json` positive cases admit; every negative case (including `packs/negative/*`) is refused with the expected error class.
- Set C, the `hub-sync-v1@1.3.0` files that 1.4.0 inherits: the schema 2.2 replacement manifest is validated against the 1.3.0 `sync-manifest.schema.json` (`protocol/conformance/hub_sync_14.py:209-221`), the no-op receipt against 1.3.0 `noop.schema.json` (1.4.0 `openapi.json`), the 422 and other sync errors against 1.3.0 `sync-error.schema.json` (`src/api/server/hub_sync_v1.rs:1017-1023`), and the signing-keys document against the 1.3.0 shape (above). 1.4.0 pins the 1.3.0 `SHA256SUMS` digest `f7e990cc...6013` at `protocol/profiles/hub-sync-v1/1.4.0/profile.json:28`.
- Not required for H1 (1.3 selector path only): 1.3.0 `bootstrap-hub-sync-v1-1-3-selected`, `schema-2-1-*`, `changes-since-changed-set*`, `changes-since-rebase*`, `changes-since-request*`, `prepared-*` (examples, packs, schema, contract, SQL), `status-tables*`, `rebase-hint.schema.json`, `changed-set-receipt.schema.json`, `changes-since-request.schema.json`, `cases.json`, `openapi.json`. Prepared map months are out of H1 scope; adding them needs the change procedure in section 6.

Each `SHA256SUMS` was checked with `shasum -a 256 -c` at the commit: 0 mismatches in all three directories. The sha256 values below were computed from `git show 1a5eeb8:<path>`.

### Set A - hub-http-v1@1.3.0 (whole directory, 32 files)

| Path (relative to `hub/`) | sha256 |
|---|---|
| `protocol/profiles/hub-http-v1/1.3.0/SHA256SUMS` | `28957c2dfcca9efeefc7d7fee230ef769ee3c73833e60e0b0769d93bcf8b7221` |
| `protocol/profiles/hub-http-v1/1.3.0/auth.schema.json` | `144ced9c204c811718826ff9d224b3d20222f7d7d9cddd001d6bc558c62f5d38` |
| `protocol/profiles/hub-http-v1/1.3.0/cases.json` | `b53c93132c527a294e6652f5ba7b2abbb612466dce0088ffb7ef9a87e1f1f454` |
| `protocol/profiles/hub-http-v1/1.3.0/cursor.schema.json` | `c639297707e29bc8dcf1bdd3106dabca00d41df3092d546536724ead45084e5e` |
| `protocol/profiles/hub-http-v1/1.3.0/discovery.schema.json` | `e0413efcb148fc21e3b7031d560cc8e914dd0805c634bd7a36e4f5641cd3d94b` |
| `protocol/profiles/hub-http-v1/1.3.0/errors.schema.json` | `76bf134fe90f7c0bc91b727ccd8bf692ea50a321fc47bc85a07171e70c606f5e` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/charge-samples.json` | `cf002dc116d6542db68601cdc8b273d33a8407a163a02ed0560360ae2121d064` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/charge.json` | `88f95cc42b14077d941e12a9d8fdc5592294f54eaead9d0bb6c820bbfbc44f07` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/charges.json` | `c1715920bfc50c63239e35daac6c2757eda181e681b79520f53bab86e49e4531` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/claim.json` | `8eb1ac46f72762321575d457d6bbd1ed7b1def904de9c07448b67d0659b15e1d` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/current.json` | `9f211a60af397b6a0931e2b9bc534340dffe8d88d96dc2afe3e8032cb75dfe65` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/discovery-unsigned.json` | `2a42242703dc8062bbe68d331c7bcf983b320cf27cc7b023307c2ddd23868bd2` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/discovery.json` | `7d8a3f09ea9eebef726eaf0c04a388d49d56222f8d7baf49c2a011694a176599` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/drive.json` | `27c4e0234197edf60862057a0b970437502a0254d8b6867646345c86bdc8fbf4` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/drives.json` | `dc3062db246f3115a93ebf3dccf49ee6a94a0040b4093c84905b1ab2efa41587` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/error-charge-not-found.json` | `3cff948f57fd2f0cc67ca4f05e80e263f7b960ccba68e7b4563067f8f9c61f3a` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/error-drive-not-found.json` | `15c70569632276b247bbb326ea58a193a1172f0969f05b73b43319be9992d5b9` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/health.json` | `27cd5e17b843fd061cdec83140a87f30365f09f1d27704aa5ae98c58d303347b` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/invitation.json` | `9ecf1cf49edac1fed91a0e92729d8d77c4ff13634f212555973a7003f1d4e926` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/positions.json` | `62abf212a8308b74511824172c0738a1ae0c50d36946f07020b9e7e68701f7bb` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/ready.json` | `9994e13386b29bde4071dd062d8c4ab8dbb6b4b877f968b4a34fb2c7b0ead65e` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/rotate-max-lifetime.json` | `6716e8fe24eb6f730d1af19177dbddc712ba5c8b004b0f9dbf59e246bcf674a1` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/rotation-grace.json` | `84d1d777e5efa6940e5082159273ad12f4fe2f29625ee1417763f36efcd2be6f` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/sync-schema-2-2-noop-unavailable.json` | `cdeb6c5247b38c4d701df14dfc6f58e7feac97408a3fe9492654dd0bf250b01d` |
| `protocol/profiles/hub-http-v1/1.3.0/examples/vehicles.json` | `36b77389bac75fb247c6e0da2baf284511f40a808227b38d7543b2d199437150` |
| `protocol/profiles/hub-http-v1/1.3.0/field-semantics.json` | `0e4d3ba58e4aaea2afb04fbf6b09a1fedb58fd4066d98b69de54e7938c211cff` |
| `protocol/profiles/hub-http-v1/1.3.0/openapi.json` | `9e35003165cfa746ba30f9f25009034a64ca12d84c483617c383b3e8de5b45a7` |
| `protocol/profiles/hub-http-v1/1.3.0/profile.json` | `69af6ffa20f2e0650e3cc6014e754f88a01a2846f3e746704b23af6736f1b2c0` |
| `protocol/profiles/hub-http-v1/1.3.0/resources.schema.json` | `cfebb611a5e721f7cc7860cb4551796ff0f1e8a3e80006d38b65eabefff70523` |
| `protocol/profiles/hub-http-v1/1.3.0/rotation-grace.schema.json` | `e103cad1691205351104291fce9177c16ec5ad562448a032b6a99b6dd8a3b099` |
| `protocol/profiles/hub-http-v1/1.3.0/sync-regression.json` | `c5a26eaafe469e4c7d445cd8f47f5d64aa1f95de434e541cc2c7c39a8ced26a2` |
| `protocol/profiles/hub-http-v1/1.3.0/sync.schema.json` | `8531555a9f65aae02a66018c7b39d0829151269adca9b3052d0759120acaed02` |

### Set B - hub-sync-v1@1.4.0 (whole directory, 36 files)

| Path (relative to `hub/`) | sha256 |
|---|---|
| `protocol/profiles/hub-sync-v1/1.4.0/SHA256SUMS` | `5e7020d8ff38e8b1a5a6c50f079cddfdfae605d87f9f27f471edb0bf76901c02` |
| `protocol/profiles/hub-sync-v1/1.4.0/cases.json` | `4bf9d994a0ae62a8d3e6dd91cbe823d03e664b7fa7b68b25fafd9b0e8c994d4f` |
| `protocol/profiles/hub-sync-v1/1.4.0/changes-since-request.schema.json` | `1f1481b643c64eec62d4eac868b4a4f8d32d28ef45fdd889ba708d4ab6f125c5` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-absent-drive-missing-detach-scope.json` | `cb9df719883deced45b7a2588f3760e6665cfddbda012159e10b40d186ca72a8` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-absent-drive-missing-surviving-position.json` | `3e747fa01244228aed331ad71fbcd214ac134fd8a7403e8bee44be6e4b4090d8` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-absent-drive-surviving-position.json` | `a78ca3ab360d218ac192859105f079d7ae3fbabe96d84820facb453e0c8a8d3a` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-changed-set.json` | `f094b19f0273518c88c828c1b5f35daab929b77a4173d71738c1e9d08fd94f84` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-missing-closure.json` | `c6229ef7638f310aeabcfb8870618c9b6ccea59ddb316e989aaaf13a8fdb9854` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-over-limit.json` | `29e8b55573409f54154070e1ed84609ebfdf8759b2bffbcdb7ddce9e75ecd75a` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-rebase-large.json` | `cc7147a34e933462a068dbf00dbaa413cf7e096371707a6f7223c3d190c8fcbd` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-rebase.json` | `817855a66a36b38ed4e3d89c2037bbf966ace9cd1396424a786a25b688ad7f7d` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-wrong-binding.json` | `6b334f962630a01c48939da1591eaf30151925841ee22836bbcf668872b1e664` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-wrong-generation.json` | `0f4a65c2d9200927441b4f786aa849d147056f15d3db6508697fd8afca17891b` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-wrong-open-state.json` | `c91b9939990a5d42351ec8ab28d1405b8a4683545cb3972dfb5ce251735bde42` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-physical-wrong-source.json` | `362f1b22d8a56cb70f9aca2d9a2da6460edf41ee411c3e61bf3c0c1dbbf60fbf` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/changes-since-request-physical.json` | `68e304aaadd1f5394b99bdbdec3f4011e42bb8dfdd0830cf587c364300827f0f` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/signed-full-manifest-42.json` | `f430601b7197404e69bc85bad960917e5ecec7f02604f52610dd023e9c3ffbc1` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/signed-full-manifest-43-large.json` | `26bfc9b0c61095f9b0a18c9aab64cf2b686c436ed00516b180e0fc9e223caf04` |
| `protocol/profiles/hub-sync-v1/1.4.0/examples/signed-full-manifest-43.json` | `8b5ad2bc48c116cf300f5be011e69bdc0d18f8255e584ff57c8986edb6c43d80` |
| `protocol/profiles/hub-sync-v1/1.4.0/fixture-signing-keys.json` | `162e37a73ed0b6a62e7feb5cfd358536008bd47091558dcf84207018b35c84cf` |
| `protocol/profiles/hub-sync-v1/1.4.0/openapi.json` | `9abe8f63e4d80c5386b3177badfc8a68da4e612f980cc37ca23161fed723667e` |
| `protocol/profiles/hub-sync-v1/1.4.0/packs/negative/physical-absent-drive-missing-detach-scope.sqlite.zst` | `71be2fa745f1d33dbb6224d7f9f12ce66fa9f9b0d75ef85da415139836683a12` |
| `protocol/profiles/hub-sync-v1/1.4.0/packs/negative/physical-absent-drive-missing-surviving-position.sqlite.zst` | `9c294a414f26274020fc773cad1010fc408c4b62480fb64686eb3c9915741527` |
| `protocol/profiles/hub-sync-v1/1.4.0/packs/negative/physical-missing-closure.sqlite.zst` | `7ecca9292a3b3d1a2754b35a07991ce4ccddc4e437c1b1de4a633af0d43d7780` |
| `protocol/profiles/hub-sync-v1/1.4.0/packs/negative/physical-wrong-binding.sqlite.zst` | `d9e300f2464bd82bc1bb60dcd7ef8422554b87a0feff96f50916e65dd3671fa8` |
| `protocol/profiles/hub-sync-v1/1.4.0/packs/negative/physical-wrong-open-state.sqlite.zst` | `26afc073cf8d08e0f38cfd2a9a58c4b211c3e59253918506f896f6dc10487ccb` |
| `protocol/profiles/hub-sync-v1/1.4.0/packs/physical-absent-drive-surviving-position.sqlite.zst` | `5eb73c96df3550aed3c12512b13e0c11274e968be2b4ba73443b4b05d55f1e60` |
| `protocol/profiles/hub-sync-v1/1.4.0/packs/physical-changed-set-v1.sqlite.zst` | `47aff1e523b0e7b60a577e2206e6ee023f8883cbd7a6415ab0e91eb821803c15` |
| `protocol/profiles/hub-sync-v1/1.4.0/physical-changed-set-receipt.schema.json` | `0f6aacaee31f697e4d3ba6afbb8cc9fb213c11794c6b6f4ae0a50fb07e422237` |
| `protocol/profiles/hub-sync-v1/1.4.0/physical-delta-pack-v1-contract.json` | `9f75357376ac97086d271b32877cfee57b4071491266f8750ad09eda0c6607fe` |
| `protocol/profiles/hub-sync-v1/1.4.0/physical-delta-pack-v1.sql` | `037dc1729e2d056445de16d8c6a2ca567c372f5f665b8b685a6239d10c75c074` |
| `protocol/profiles/hub-sync-v1/1.4.0/physical-field-catalog.json` | `e58b821f0e3277645729d637bc2275f43f58760176117c58e3099426bb85aa10` |
| `protocol/profiles/hub-sync-v1/1.4.0/physical-rebase-hint.schema.json` | `f5a10cd2fd3bbd61feaff831c07bf17f94fa496eb35bec9b20449e85904da164` |
| `protocol/profiles/hub-sync-v1/1.4.0/physical-value-semantics.json` | `87a172309116e1e5ab4a623e0ed1f85ba95ba7a4b6933506ab38068bfb284dcd` |
| `protocol/profiles/hub-sync-v1/1.4.0/profile.json` | `d20f32ef637104ff93608bfb61cc97b5622b502e51498c5d4e7ca77845b45ee3` |
| `protocol/profiles/hub-sync-v1/1.4.0/signing-keys.schema.json` | `b067a0e85f93c50404af01f8485337cabdc7f461120de9fb1767f23e124a2970` |

### Set C - hub-sync-v1@1.3.0 files that 1.4.0 inherits

| Path (relative to `hub/`) | sha256 |
|---|---|
| `protocol/profiles/hub-sync-v1/1.3.0/SHA256SUMS` | `f7e990ccf62f3b7462838d583777694819bfa63b5f71cf8a30e3ce4e39bf6013` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/bootstrap-profile-selector-duplicate-schema.json` | `ce264a237766d09c5f368f0e8f27cac6fddd4ba0d1a0a978390d2e0c8a7e785a` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/bootstrap-profile-selector-duplicate.json` | `bf91996f6f4a7489c6405d36ed011f3bd6db7bbdc83912a7c6f6dcaefbf3cd9f` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/bootstrap-profile-selector-invalid-schema.json` | `2142e37ec7afc4e7ce0d464fa9116d6aba8cec8ba936052e71a95580191f4ef1` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/bootstrap-profile-selector-invalid.json` | `0dcc1fd6545c441fb79b0a4fc28a55f0ee84ba97ad66e0d5be2fadbdc8d184df` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/bootstrap-profile-selector-missing-schema.json` | `7e0e817576b4bc3e836573b831b90de8f0761fa44cf23da0f19cb1a0609587ab` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/bootstrap-schema-list-only-legacy.json` | `8ada71945a2aa11fefb9a4c9ce3bd7da5533927737b1590184d24ab0446c0528` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-invalid-json.json` | `871ea3e70e0e903b6418282e030c603cd73f7906826da28b943f07550099b7ba` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-invalid-request.json` | `fa88a152dcb990cb34339b3936e9d82725fdc94a1c54f7d7bb8c23b7c2d5bc5d` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-invalid-schema-range.json` | `edefa42ea8e0694340ab0e4a09b69f6ec504ab99e0e31608fa01fc70ed4eee07` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-request-too-large.json` | `8d262b451c721350e44161c9be32471276eb0324f7db5f578c43c9b4b7ea5805` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-response-2097152-bytes.json` | `7d6600cc171f47aa0bfb0f223cb301131a5646b2470f06c7cba1c30be80cd239` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-response-2097153-bytes.json` | `350237733872e8d2e89c1e9993d92a6196d0f49a7d60faf262573b8b0ef0e51d` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-schema-range-unsupported.json` | `b198ac08c57fc1dd40276f0a2da0f52037c9bdfaaeb8a216c6474a6aa94b92da` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-unknown-base-receipt.json` | `58edb8fc428377aa3b889e0c57b4748da5bc978998e59995f4298adf57d1a949` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-error-vehicle-not-found.json` | `9958634de8c4d352de5b887260ea5934422686d3f7bbbf676fd09f344fd8a35c` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/changes-since-no-change.json` | `b6e801dcdcf90d04f9d1b05855d40232efe2806bd41bbb3e761f4138af6e54c6` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/schema-2-2-multi-chunk-manifest-noncontiguous.json` | `3e472de87051afdcfda9d3ab3c2160cf276ef635dee6311dbc7bbb885fd4c54b` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/schema-2-2-multi-chunk-manifest.json` | `0ba86eec5374b79bd5024eb57c59d41cf04ebca4d7ae21ccee9593b1f5ea4b10` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/schema-2-2-single-small-chunk-manifest.json` | `e367a87042d1dc3f6d6baa0e3f9b20ead05a4ae1c90ba8296d4f3a33c0df9984` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/signing-keys-response-2097152-bytes.json` | `729bb77e914531f4920666a9aa0938abba31dd6f55c3169c27e768d891f63197` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/signing-keys-response-2097153-bytes.json` | `d47a0f9b7e6eaf58eefb06f610a252d58711d760bff1337305c99302a3829cb9` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/signing-keys-vehicle-bound.json` | `7d905b694786d8d42a602575e3628ba778ddcd28f50a05566353d599c8057ed2` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/sync-manifest-response-2097152-bytes.json` | `1874c856c92d88355276c36ebbe0b3939721845cbbbe3d32e29d455487c56958` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/sync-manifest-response-2097153-bytes.json` | `fe2ead3104fb6477f87ddf5d449c9612936df1ca3478e77ed06fdd347903532a` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/sync-noop-response-2097152-bytes.json` | `7ef1d061307e4db3d19eed82e0f8513eae0a1d71de098456af58ba5c60a75659` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/sync-noop-response-2097153-bytes.json` | `8b94745c0488f4fa9af73c82f75fd3606f35f0bd86afa3dd663f6cb8a1189ab6` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/sync-noop-signed.json` | `4f179064d937faf28aff5467a410f09557e22e948ecbfd490acc3550bec54af6` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/sync-noop-unavailable-cacheable.json` | `d5ccb38de86918a818ebe6ec62233e1d42c48b7dc16d75395bd8fbb3a69d7a6a` |
| `protocol/profiles/hub-sync-v1/1.3.0/examples/sync-noop-unavailable.json` | `5d4a3cd3cbbbe89eddc8905e4413e063dec3d96d566ea1eff91b5277ff30fb53` |
| `protocol/profiles/hub-sync-v1/1.3.0/fixture-signing-keys.json` | `d7efb6cdcebe64d347f1d5bf98bcc38bfc9db598cd0076fea32c8aec191e26df` |
| `protocol/profiles/hub-sync-v1/1.3.0/noop.schema.json` | `f699638ef99b418d009934fe1781668be97bf7fd6a41ec22c7eece02cf8c0cfb` |
| `protocol/profiles/hub-sync-v1/1.3.0/profile.json` | `d2b4b2824cd7f073b8d5f2ff6cebd7ac2942087619f7711648170279e472467f` |
| `protocol/profiles/hub-sync-v1/1.3.0/signing-keys.schema.json` | `46dfa630d22934ee675efbe8748673bbf1e934524c0eb1b6b756f338fc2d8a5c` |
| `protocol/profiles/hub-sync-v1/1.3.0/sync-error.schema.json` | `31be996a7cc8273e05c1924642d5a1d8fd95d8a6da56228f70d9d8f22d9f8c0b` |
| `protocol/profiles/hub-sync-v1/1.3.0/sync-manifest.schema.json` | `f6af72045acdc0db1532b39c843d5b1c93447f0f255d1b1e3957ffc4f86e9cf6` |

### Set D - reference checkers (code, not fixtures; pinned for reproducibility)

| Path (relative to `hub/`) | sha256 |
|---|---|
| `protocol/conformance/runner.py` | `01e4e0563e74159fd3a1c101fe99e9a1799dfc9b91073dc51d5d30fc0ae8198a` |
| `protocol/conformance/run` | `6c37fe5835fee5424388f6f7dce03ec9ec16b7220c180d240314108adef420f4` |
| `protocol/conformance/hub_http_13.py` | `dd331f352254062ce21abed6458e9f438f724bbe2b319f207a22a45a69c265a6` |
| `protocol/conformance/hub_sync.py` | `46fa96a2c1fb660736126d146e1544d4c70eb484e603b48f0a87d5f2a1f8f3f9` |
| `protocol/conformance/hub_sync_14.py` | `56f211eac2f47120380a6c8a847bebc213dd644bef233b179e99aec3be8b9ce1` |

## 3. Per-device tokens

Pairing, rotation and revocation are served only when paired-device authentication is on; otherwise rotate and revoke answer an empty 404 and `auth.revoke` is not advertised (`src/api/server.rs:1782-1784`; `src/api/server/device_revoke.rs:20-25`; `src/api/server/discovery.rs:37`; profile `protocol/profiles/hub-http-v1/1.3.0/profile.json:962`). Every bearer route answers an invalid bearer with an empty 401 and `WWW-Authenticate: Bearer` before any path segment is read (`profile.json:994-1000`; `src/api/server.rs:2366`).

| Rule | Value and behaviour | Profile | Hub code |
|---|---|---|---|
| Claim | `POST /v1/pairings/{pairing_id}/claim` with `secret` and `device_name` (1 to 128 UTF-8 bytes, no control character; a bad name is 422 and consumes nothing). Invitation single use, default 900 s. Validate the TLS pin before sending the secret | `profile.json:433-450`, `:475` | route `src/api/server.rs:904`, handler `:1722` |
| Initial expiry | claim time + 30 days, capped at the device's absolute maximum | `profile.json:460-461` | `src/storage/db.rs:66`; `src/storage/db/identity_and_audit.rs:248-251` |
| Sliding lifetime | 30-day sliding policy for the current bearer only, capped by the absolute maximum: on authentication the Hub computes now + 30 days (capped) but writes the new `expires_at_ms` only when it would move by more than 15 minutes, or the authentication stamp is more than 15 minutes stale; otherwise the stored expiry is left unchanged. Use of a grace bearer never renews or stamps. The App does not compute an expected expiry after each request; it relies on the `expires_at_ms` returned by claim or rotate and on 401 | `profile.json:460-461` | `src/storage/db/identity_and_audit.rs:347-369` (coalesced write), `:385-396`, `:444-462` (grace never slides); threshold `src/storage/db.rs:75-80` |
| Absolute maximum | default 180 days from pairing; owner-configurable 1 to 3650 days | `profile.json:452` | `src/storage/db.rs:73`; `src/runtime/config.rs:81-91`, `:104-117`; `src/api/server.rs:397-399` |
| Rotate | `POST /v1/device/rotate` with the current bearer; 200 returns `device_id`, `access_token`, `expires_at_ms`; successor expiry is the later of the stored expiry and now + 30 days, capped | `profile.json:465-473`, `:695-712` | `src/api/server.rs:905`, `:1781-1806`; `src/storage/db/identity_and_audit.rs:484-559`; `src/storage/db/device_credentials.rs:122-128` |
| Rotate at maximum | 200 with the current bearer and expiry unchanged and `reason` `max_lifetime`; nothing issued; the App asks the owner to re-pair before `expires_at_ms` | `profile.json:453-461` | `src/api/server.rs:1796-1798`, `:2739-2758` |
| Grace rotation | the replaced bearer stays valid for normal requests until rotation time + 86400000 ms (exclusive); a retry of rotate with it inside the window returns the same successor, never a new one; only the latest rotation's predecessor has grace; after the window it is 401 | `profile.json:466-472` | `src/storage/db.rs:74`; `src/storage/db/identity_and_audit.rs:444-462` (grace bearer authenticates, never slides), `:504-532` (retry answered with sealed successor; grace row written) |
| Self-revoke | `POST /v1/device/revoke` with the current or grace bearer and an empty body revokes the calling device: 204 empty, `no-store`. A non-empty body of any size is 400 and revokes nothing (never 413). Afterwards every route is 401, so a repeat is 401 and the App treats 401 on revoke as already revoked. Call it only when discovery advertises `auth.revoke` | `profile.json:464`, `:961-985` | `src/api/server.rs:906`; `src/api/server/device_revoke.rs:3-41`, `:47-59`; `src/storage/db/identity_and_audit.rs:585-610` (revocation also clears the grace successor) |
| Logout | there is no separate logout route. App logout = self-revoke as above, then discard the stored bearer and pinned endpoint whatever the outcome (204 or 401 both mean revoked; on 503 or a network error keep retrying revoke or tell the user the Hub still lists the device). Owner-side revocation of a device runs on the Hub (`src/application/main/control.rs:472`) and reaches the App as 401 everywhere | `profile.json:464` | `src/api/server/device_revoke.rs:20-41` |
| Refusal | an unknown, revoked, expired or past-maximum bearer is refused | `profile.json:994-1000` | `src/storage/db/identity_and_audit.rs:316-338`, `:482-484` |

## 4. Pagination and cursors

HTTP query pages (`hub-http-v1@1.3.0`, routes drives, drive positions, charges, charge samples; `profile.json:393-428`; `src/api/public_query.rs`):
- Query: `from_ms` inclusive (default 0), `to_ms` exclusive (default signed 64-bit maximum; omit to get it), `from_ms < to_ms`, `limit` 1 to the route maximum, `cursor` the opaque `next_cursor` unchanged. Unknown parameters and malformed values are 400 `invalid_query`; `invalid_limit`, `invalid_time_range` and `invalid_cursor` apply to well-formed values (`profile.json:404-430`).
- Limits (default / maximum): drives 100/500, charges 100/500, positions 1000/2048, charge samples 1000/2048 (`src/api/public_query.rs:17-24`; `profile.json:366` and neighbours).
- Response: `items` in route order and `next_cursor` (string, or null on the last page) (`profile.json:417-420`). A page is at most 1048576 bytes and never splits an item; it stops before the item that would exceed the cap and carries a cursor after the last included item; an item that alone exceeds the cap is 503 `service_unavailable` (`profile.json:404`, `:410`; `src/api/public_query.rs:440-475`).
- Caching: strong ETag (quoted lowercase hex SHA-256 of the body), `Cache-Control: no-store`, `If-None-Match` gives 304 empty (`profile.json:393-403`).
- Cursor `tqp1`: grammar `tqp1.<116 lowercase hex>.<64 lowercase hex>`, opaque and HMAC-tagged with the Hub installation key, bound to cursor kind, vehicle, scope id, exact `from_ms` and `to_ms` (`profile.json:144-200`; `src/api/public_query.rs:29-31`, `:513-566`). The App preserves it byte for byte, percent-encodes it once as a query value, never parses or logs it, resends the same `from_ms` and `to_ms`, and may change `limit`. Reuse on another Hub, vehicle, scope or window is 400 `invalid_cursor` (`profile.json:155`; `src/api/public_query.rs:555-566`).
- Legacy `tqd1` drives cursor: accepted for one release, never issued; the App never sends it (`profile.json:156-166`; `src/api/public_query.rs:36-37`, `:536-538`).
- `query.drives` is advertised only when the Hub holds a cursor key (`src/api/server/discovery.rs:32`); clients use only advertised capabilities (`protocol/docs/reference/versioning.md:65-68`).
- Only closed drives and charges are listed; an in-progress session is 404 (`profile.json:988-991`).

Sync checkpoint, the sync-side cursor (`hub-sync-v1@1.4.0`):
- The App's position is its base checkpoint: `source`, `base_receipt_id`, `base_manifest_id`, `base_manifest_sha256` (exact signed-manifest bytes), `base_manifest_schema`, `from_sequence`, `schema_version_range`, `accepted_changed_set_formats`, all required (`protocol/profiles/hub-sync-v1/1.4.0/changes-since-request.schema.json:95`). The Hub verifies every binding before answering; unknown or mismatched bases fail closed (`profile.json:10`).
- Answers: base at head, signed `no_op` 200 (`src/api/server/hub_sync_v1.rs:832-850`); base is the immediate predecessor with a stored delta, `physical_changed_set` 200 carrying changed rows plus full context of impacted roots (`:851-872`; `profile.json:14`); any older retained base or a missing delta, signed 409 complete schema 2.2 replacement with an exact 1.4 retry request (`:877-921`; `profile.json:12`); expired, unknown or mismatched base, unsigned 422 with body `code` `unknown_base_receipt` (`:780-830`, `:1017-1023`). The error body carries only `code` and `message` (`protocol/profiles/hub-sync-v1/1.3.0/sync-error.schema.json:3-32`); there is no retryability flag (the final argument at `:1022` is `no_store`, per the declaration at `:513-519`).
- Recovery policy for H1 (a client policy set by this contract; the 1.4 profile names no recovery, as M07-T01 section 2 records): only on status 422 with body `code == unknown_base_receipt`, the App abandons that checkpoint and runs a full bootstrap with the 1.4 selector (`src/api/server.rs:1825-1835` dispatches it to `bootstrap_manifest(..., true)`; `src/api/server/hub_sync_v1.rs:234-270` returns the current public schema 2.2 snapshot without consulting the rejected base). It verifies and applies that complete snapshot, then adopts its new checkpoint. It keeps its materialised local data until the replacement is admitted; abandoning the checkpoint never deletes local history first. It never repeats the rejected request.
- Other 422 codes on the 1.4 route (`invalid_request`, `invalid_schema_range`; `src/api/server/hub_sync_v1.rs:354-365`, `:421-431`) are client request defects: the App keeps its checkpoint, reports the error and corrects the request; it does not bootstrap. On a transient failure (network, 503) it keeps the checkpoint and retries.
- Replacement chunks cannot be reused across heads: packs embed the head identity and are content-addressed (M07-T01 section 2).

## 5. What H1 does not deliver (post-handover gap)

- Under H1 the App receives new drives only when the importer rotates the physical head; the live collector publishes lineage 2.1, which the 1.4 path does not carry (`docs/development/v7/live-sync-wire.md:7`).
- Before handover the source application stays the refresh owner; imports keep rotating heads and 1.4.0 delivers new drives at each rotation, at full-replacement cost for clients more than one head behind (M07-T01 section 2).
- After the source-application-to-Hub handover, drives collected live by the Hub are not delivered to the App under H1. A rotation from a pure source stage leaves live-only rows out (`docs/development/v7/live-sync-wire.md:42-43`). DEC-005 states this gap (`ws:.plan/DECISIONS.md`, DEC-005).
- `hub-sync-v1@1.5.0` (candidate, not served) closes it as a separate revision; the handover waits for it (DEC-005). A 1.4 checkpoint upgrades to 1.5 without a rebase, manifest-only on the same head (`protocol/profiles/hub-sync-v1/1.5.0/profile.json:50`).
- Also outside H1: prepared map months (1.3 sync prepared artefacts), vehicle commands, and the 1.3 changed-set path.

## 6. Change procedure

What needs a new revision:
- Any changed byte in a profile directory is a new profile, never an edit (`protocol/docs/reference/versioning.md:49-54`). Adding an optional field, token or route is a new minor; removing or retyping a field, changing an enum value or a route's status set is a new major (`protocol/docs/reference/versioning.md:42-47`; `protocol/profiles/hub-http-v1/1.3.0/profile.json:62`). A patch only clarifies text or fixes a defect without changing a valid request or response (`versioning.md:37-38`).
- Changing a sync selector value, changed-set format, size limits, signing rule or fallback is a new sync revision (`protocol/profiles/hub-sync-v1/1.4.0/profile.json:2-38`).

What needs a decision:
- Any change to the H1 frozen pair (`hub-http-v1@1.3.0` with `hub-sync-v1@1.4.0`), to a served status, or adoption of `hub-sync-v1@1.5.0` needs a new DECISIONS.md entry and a re-baseline of the Hub and App plans (DEC-005 consequences; M07-T01 section 5). A Hub change that alters any byte or digest in sections 1 and 2 also reopens this contract (new M07 task, new recorded commit).
- Additive changes within 1.x that the App can ignore (unknown fields and capability tokens) need no App change (`profile.json:62`), but a new minor still needs the decision above before the App binds to it.

How the App detects a revision change:
- HTTP: read discovery `profile` on each connect, parse the revision into numeric major, minor and patch, and compare numerically with 1.3.0 (never as strings). `hub-http-v1@1.3.0` exactly is the H1 match. A later 1.x revision (numerically greater than 1.3.0 with major 1) is a later compatible revision under the additive policy: keep operating on the 1.3.0 rules (ignore unknown members and tokens) and report the changed identity. An earlier revision (such as 1.2.0, retired as an advertised revision, `versioning.md:40-41`), a malformed identity, a missing member or a different major is unsupported: stop and report; no downgrade contract exists. Bind to `profile`, never to `version` (`src/api/server.rs:1477`; `discovery.schema.json:82-85`; `versioning.md:20-23`, `:33-47`).
- Capabilities: re-read the discovery capability list on each connect and use only advertised tokens (`versioning.md:65-68`); a lost `query.drives` or `auth.revoke` disables that feature.
- Sync: the App always sends the 1.4.0 selector. An empty 406 no-store on bootstrap means "selected bootstrap unavailable", not a revision change: the same response is returned for an unsupported selector (`src/api/server/hub_sync_v1.rs:222`, `:1026-1031`; `src/api/server.rs:1833-1835`) and, under the unchanged 1.4 selector, when signing is unavailable (`hub_sync_v1.rs:239-241`), the physical admission is not public (`:262`) or there is no schema 2.2 physical head (`:263-270`; `protocol/profiles/hub-sync-v1/1.4.0/profile.json:2`). The App keeps its local data and reports that the cause may be an unavailable head or an unsupported selector. Discovery identifies the HTTP revision only and lists no served sync revisions; the 1.4 selector cannot announce that a newer sync revision exists, so a sync revision change reaches the App only through the decision procedure above. The signing-keys document's `profile_id` (currently `hub-sync-v1@1.3.0`) is validated exactly by the 1.4.0 key schema; a different value fails closed.
- Fixture drift: the App's test suite pins the three `SHA256SUMS` digests in section 2 (rows `.../1.3.0/SHA256SUMS` for HTTP, `.../1.4.0/SHA256SUMS` and `.../1.3.0/SHA256SUMS` for sync). A mismatch when refreshing fixtures from the Hub means a new profile and triggers this procedure.

## 7. Notes and open points

- Conformance runner coverage: `./conformance/run` runs sync 1.3.0 cases and the HTTP 1.3.0 offline checks, but not sync 1.4.0; 1.4.0 has `protocol/conformance/hub_sync_14.py` and unit suites (`protocol/docs/reference/verification.md:21`; `protocol/conformance/runner.py:62-106`). The App's 1.4 admission must be tested against Set B directly.
- The 1.4.0 key schema const was corrected in place under DEC-005 rather than in a new revision (REV-M07-T02 risks); the bytes frozen here are the corrected ones.
- Runtime admission by an installed Hub or the App is separate and open (`protocol/docs/reference/verification.md:12-13`); this contract freezes the wire, not acceptance.
