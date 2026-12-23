# Release hardening research

## Decision

Make release harder to inspect and tamper with. Keep security-critical decisions
off the client. Order: secure architecture, Apple protections, release strip,
artifact verification, then narrow obfuscation.

This is research only. No source/build changes outside `ideas/`.

## Current verified baseline

The 8 August `xcodebuild -showBuildSettings` check selected the default macOS
destination. Its effective `Teslatlas` Release resolves to the table below;
repeat this for explicit iOS and Catalyst/macOS archive destinations before any
release claim.

| Control | Current result | Assessment |
|---|---|---|
| Swift compilation | `wholemodule` | Present. |
| Dead stripping | `YES` | Present. |
| Product stripping | `YES`; style `all`; Swift symbols `YES` | Present. |
| Testability | `NO` | Present. |
| Debug conditions | No explicit `DEBUG` condition | Assert against archive. |
| Debug information | `dwarf-with-dsym` | Correct. Keep dSYM private. |
| App Sandbox | `YES` | Present. |
| Hardened Runtime | `YES` | Present. |
| JIT/library validation exceptions | Absent | Keep absent. |

Evidence: 8 August effective `xcodebuild -showBuildSettings`; [project Release
defaults](../app/Teslatlas.xcodeproj/project.pbxproj#L520-L540),
[target Release hardening](../app/Teslatlas.xcodeproj/project.pbxproj#L600-L654),
and [current entitlements](../app/Teslatlas/Teslatlas.entitlements#L5-L12).

**Do not delete dSYMs.** A dSYM normally lives beside the archived product, not
inside `.app`; retain it privately for crash symbolication. Prove no dSYM/debug/
test artifact is inside the shipped bundle.

## Release policy

Apple documents the stripping and Swift settings in its
[Build Settings Reference](https://developer.apple.com/documentation/xcode/build-settings-reference).

| Requirement | Release policy |
|---|---|
| `-O` | Set `SWIFT_OPTIMIZATION_LEVEL = -O` explicitly in Release. Current output does not print an explicit value. |
| Whole module | Keep `SWIFT_COMPILATION_MODE = wholemodule`. |
| Dead code | Keep `DEAD_CODE_STRIPPING = YES`. |
| Symbols | Keep `STRIP_INSTALLED_PRODUCT = YES`, `STRIP_STYLE = all`, and `STRIP_SWIFT_SYMBOLS = YES`. |
| Debug/test | Keep `ENABLE_TESTABILITY = NO`; no `DEBUG` condition; no preview/demo/test resource in production target. |
| dSYM | Keep `dwarf-with-dsym`; never ship it in `.app`. |
| Verification | Archive Release and inspect archive, never only project values. |

Stripping is not obfuscation. Swift metadata, Objective-C entry points, localised
strings, and required dynamic symbols may remain. Treat binary as observable.
Never ship secrets or client-only authorisation. Any future server enforcement
belongs to a separate private Teslatlas service, never the OSS Hub.

## Runtime and sandbox

[Hardened Runtime](https://developer.apple.com/documentation/security/hardened-runtime)
protects macOS process integrity and normally prohibits JIT; notarized macOS
distribution requires it. Keep Sandbox/Hardened Runtime. Add no exception unless
a real user requirement cannot work otherwise.

Release deny list:

- `com.apple.security.cs.allow-jit`
- `com.apple.security.cs.allow-unsigned-executable-memory`
- `com.apple.security.cs.allow-dyld-environment-variables`
- `com.apple.security.cs.disable-library-validation`
- `com.apple.security.cs.disable-executable-page-protection`
- `com.apple.security.cs.debugger`

Current entitlements request only sandbox, outbound network client, and the app
Keychain group. Keep that minimum set. No permissive self-signed-certificate mode.

## App Attest + short-lived tokens

[App Attest](https://developer.apple.com/documentation/devicecheck/establishing-your-app-s-integrity)
uses a device-held key to assert request integrity to a server. Apple’s
[server validation guide](https://developer.apple.com/documentation/devicecheck/validating-apps-that-connect-to-your-server)
requires a fresh one-time challenge for attestation/assertion validation.

It does **not** apply to the Hub. Hub pairing, transport, packs, and OSS source
are outside this app-only hardening scope and remain unchanged.

```mermaid
sequenceDiagram
    participant App as "Teslatlas iOS app"
    participant Edge as "Optional operated service"
    participant Apple as "App Attest"
    App->>Edge: "Request one-time challenge"
    Edge-->>App: "Unique one-time challenge; threat-modelled TTL"
    App->>Apple: "Attest once / assert at token mint"
    App->>Edge: "Request hash + assertion"
    Edge-->>App: "5–15 min audience-scoped token"
```

Best fit: only a future separately authorised Teslatlas-operated private
endpoint. With no such endpoint, do not ship dormant App Attest or token code.
Proposed policy, subject to that service's threat model: after server validation,
start with a 5–15 minute token restricted by audience, device/account,
method/path, expiry, and rotation ID. Store attested key ID and assertion counter
server-side. Apple requires fresh one-time challenges and server validation; it
does not mandate these example TTLs or scopes.

Do not use App Attest for the OSS Hub or offline features. Apple notes support is
not universal, and local-first history/PDF production must still work.
Use assertions on registration, token mint/renewal, and sensitive operations —
not every local mirror read. Failure is a server denial, never a client decision.

## Narrow obfuscation

[OWASP MASVS resilience guidance](https://mas.owasp.org/MASVS/11-MASVS-RESILIENCE/)
frames obfuscation as defense in depth, not security architecture.

| Candidate | Do? | Reason |
|---|---|---|
| Server authorisation | No client-only check. | Enforce only on an explicitly authorised Teslatlas-operated private service, never the OSS Hub. |
| Embedded secrets/API keys | Never embed. | Obfuscation cannot secure shipped secret; user credentials remain Keychain-managed. |
| TLS pins/protocol constants | No generic string obfuscation. | Integrity/rotation matter more. |
| Sensitive anti-tamper route/check labels | Yes, narrowly, after threat model. | Raises static-analysis cost. |
| Commercial feature hints | Maybe, only server-enforced. | Bypass remains useless. |
| User-facing strings/accessibility/diagnostics | No. | Avoid regressions/support harm. |

Use a tiny isolated release-only shielding target for approved sensitive checks.
It must never contain real secrets or authorisation logic.

## Release proof gate

| Check | Required result |
|---|---|
| Archive settings | `-O`, whole-module, dead stripping, strip-all/Swift symbols, no testability. |
| Bundle contents | No `.dSYM`, test bundle, preview/demo payload, debug plist, or test flag in shipped `.app`. |
| Entitlements | Sandbox/Hardened Runtime present as applicable; deny-list exceptions absent. |
| Signing | `codesign --verify --deep --strict --verbose=4` passes. |
| Symbols | `nm`/`dwarfdump` finds expected dynamic symbols only; dSYM stays outside app. |
| Secrets | Scan finds no credential, token, development URL, or debug override. |
| Network | TLS pinning/certificate-change rejection works; no self-signed bypass. |
| App Attest | If operated service exists: replay, expiry, reinstall, fallback, scope tests pass. |

## Next action

After the app-only feature gate, make one reproducible Release archive. Run the
proof gate. Change only settings the archive proves missing. Current effective
config already meets most requested stripping/runtime controls.

## Evidence → finding → path

| Evidence | Finding | Path |
|---|---|---|
| Effective Release settings | Most strip/sandbox controls resolve correctly. | Archive/assert them; explicitly lock `-O`. |
| Entitlements | No JIT/library-validation/debug exceptions. | Preserve minimum set. |
| OSS Hub boundary | Hub security and protocol are outside this goal. | Leave Hub byte-for-byte unchanged. |
| Apple App Attest | Validates calls to operated server with replay-resistant challenge. | Only future online endpoint + short token. |
| OWASP MASVS | Obfuscation is not authorisation. | Only sensitive client checks/strings after threat model. |
