# Brief M05-T12 - sweep the literals the App rename changed and put back any stored or compared bytes

## Context
- App repository `/Users/owner/dev/source/teslatlas-service/app`, `main` at 9821c0b9 (the parked candidate). The rename M05-T10 was a scripted swap plus hand-written migrations and is merged. The Hub's rename, done with the same tool, has just been found to have changed a stored-format marker that the keep-list missed (two blocking defects). This task checks the App for the same class before the candidate goes on a phone.
- Worklist: `/Users/owner/dev/source/teslatlas-service/app/.plan/work/M05-T10/changed-literals.tsv`: 3,792 rows, every literal whose bytes differ between 9b8b38f5 and 9821c0b9 in non-test, non-doc files (columns: path, line, shape, hint, old, new). It was made by `/Users/owner/dev/source/teslatlas-service/.plan/work/M08-T12/changed-literals.py`; run that again on your branch to see what is left.
- What the Hub still sends and stores under the earlier spelling, until a later joint switch: the pairing link scheme `teslatlas-hub://`, the `x-teslatlas-*` headers, `/.well-known/teslatlas-hub`, the `urn:teslatlas:` ids, `teslatlas-sync`, the `application/vnd.teslatlas.*` media types, `teslatlas-physical-v3-delta-v1` and `teslatlas-prepared-v1`. The Hub accepts both spellings on input.
- Kept on purpose in the App by the owner: the App Store bundle id `com.magrathean.TeslatlasApp` and the StoreKit product ids.

## Task
1. Classify every row whose shape is `ident` or `config-line` under `Tesatlas/`, `tesatlas-core/`, the two Info plists, the entitlements and the Xcode project. Take a `prose` row only when its text is compared, parsed or stored and not just shown. For rows under `Scripts/`, `architecture-visuals/` and the build scripts, take only values that the app or the core also reads at run time or that are checked against something the app writes; say in one line how you decided the rest.
2. Classes: `shown` (text for a person or a log); `build` (build, packaging or test tooling); `moved` (a name an install holds: folder, file, bundle or defaults domain, defaults key, Keychain service or account, background-task or notification id, URL scheme, environment variable; name the code that carries the earlier value over, path:line; no carrying code is a finding); `bytes` (stored in a file, database, Keychain value or export; hashed, signed or authenticated; compared with bytes an earlier build or the Hub wrote; sent to or expected from the Hub, Apple or a licence issuer). A `bytes` value must be the earlier bytes unless both ends ship together inside this bundle.
3. Settle these candidates first: `tesatlas-core/src/db/prepared_pack_v1.sql:3` (its payload check against what the Hub writes, and whether anything uses that file); `DirectDistributionLicenceStore.swift` (`com.teslatlas.direct-licence`); `DirectDistributionProductionTrust.swift` (`teslatlas.mac.full`); `DirectDistributionLinks.swift` and `Info-DirectDistribution.plist` (`com.magrathean.teslatlas.licence`); `tesatlas-core/src/db/sync.rs` (`teslatlas-incremental-topup-parity-v1`).
4. Fix: restore each `bytes` literal that changed, and add or adjust a test that pins the bytes. For a `moved` name without carrying code, add the smallest migration, or say why no install can hold the earlier value. Write the keep rules your fixes need, one per line in the rename tool's format, to `app/.plan/work/M05-T12/keep-additions.txt`; do not edit `scripts/rename/keep.txt` yourself (another writer has it tonight).
5. Write `app/.plan/work/M05-T12/literal-sweep.md` (one line per distinct old value or plain group, with its places and one class) and `app/.plan/work/M05-T12/verify.sh`: the focused commands that prove your fixes. The lead runs it.

## Constraints
- Work on branch `task/M05-T12-rename-literal-sweep` in the App repository. Conventional commits with pathspecs. Never push or merge.
- Do not run builds, test suites, simulators or xcodebuild: the host's build slots are taken tonight by the Hub. Reading and editing only; your checks go into `verify.sh`.
- No Keychain call of any kind on this Mac (never run `security`). The project's own-code rule holds: no TeslaMate source.
- Do not change the App Store bundle id, the StoreKit product ids or the Hub wire names listed above.

## Done when
- The table is complete, the fixes are committed on the branch, `verify.sh` exists, and the RESULT lists each `bytes` fix and each `moved` gap with path:line, or says plainly that there are none.
