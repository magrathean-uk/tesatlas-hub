## RESULT M07-T04
status: partial
summary: The npm pin blocks the verify command as written. Run directly, `check-protocol.mjs` verifies hub-http-v1@1.3.0, the build and typecheck pass, and 256 of 257 unit tests pass. No fixture drift from T02 showed up, so no drift needed fixing. The one failing test is `package-surface.test.ts` ("packs public documentation..."), and it fails only on the npm pin. Item 9 is fixed: the `device_name` and error-code rules are unchanged in 1.3.0.
changes: sdk-typescript/src/hub/client.ts (the comments at :1084 and :1090 now cite hub-http-v1@1.3.0 instead of 1.2.0). Not committed, as the brief did not ask for a commit.
verification:
- `node scripts/check-protocol.mjs`: pass
- `node scripts/build.mjs`: pass
- `tsc -p tsconfig.json --noEmit`: pass
- `vitest run --project unit`: fail, 256 of 257 pass, the one failure being the npm pin
- `node --test scripts/test-npm-pack-report.mjs`: not reached, because the `&&` chain stopped at the vitest failure
- `npm run ...` wrappers: fail with EBADDEVENGINES
- I symlinked the main checkout's `node_modules` in to run these (`npm ci` hits the same pin), then removed the symlink.
risks:
- The full `npm test` path stays unproven until npm 12.1.0 is available. Candidates are `/opt/homebrew/bin/npm` (12.2.2) and the toolchain npm (12.2.0), and neither matches.
- The drift check rests on the unit suite and `protocol:check`. The `npm pack` check was not exercised.
questions_for_g: Should the pin move to 12.2.x, or should npm 12.1.0 be installed for the worker toolchain? I did not touch `package.json`, as it is outside the brief.
