## RESULT REV-CX-M02-T20
status: done
summary: verdict: approve
reviewed: 7a47832
Independent Codex review complete; Opus on claude-3 authored the change, with no prior review.
No blocking findings. Findings returned inline because the read-only sandbox prevents saving findings.md or progress.md.
changes: none
verification: PASS - git diff/log/show/status, tracked-reference search, and read-only Python byte/hash comparisons; no builds or tests run
risks: App build and AppKit suite remain unverified; the existing bridge lock has no binary subject digests or sizes
questions_for_g: none

### Findings

1. Non-blocking - `hub/docs/legal/provenance.md:33` and `:92` still describe the current proxy and bridge builds as requiring Go 1.27.3 exactly. They now require 1.27.4. Smallest fix: update both version statements in the authorised owner-controlled documentation follow-up.

2. Non-blocking - `hub/docs/legal/provenance.md:81` records the obsolete overlay digest. It identifies different patch bytes from those now built. Smallest fix: replace it with `9b0332bd05793c329dac6203ae56905b79508585460c09c5ed40206dde7aff03` in that follow-up.

3. Non-blocking, deferred metadata - `hub/provenance-manifest.json:210` still mentions the Go 1.27.3 build. The module graph itself is unchanged, so this remains valid historical context but can mislead readers about the current toolchain. Smallest fix: clarify that historical context and distinguish the current Go 1.27.4 build when the owning task updates the manifest.

The references in `hub/docs/legal/changelog.md:15` and `:18` describe the historical move to Go 1.27.3. They need no correction.

The reviewed diff changes values only. No check, comparison, refusal or test was removed, reordered, weakened or made optional. The host policy retains one Go identity and exact clang, Xcode and SDK identities, consistent with the updated build guide.

All three retained proxy binaries match their committed SHA-256 values and sizes. Both Linux sidecar proxy columns match the proxy lock; both bridge columns match the retained bridge binaries. The bridge lock contains source/toolchain identities, not binary subjects, so comparison against bridge-lock subject rows is unavailable.

The committed bridge-lock SHA-256 is `199d411a8ba2b98581ea53ceed3dda7b02223193ff55e66aa0cf1449f6075547`, exactly matching the legal lock.

The tracked overlay is byte-identical at fadcafc, 7a47832 and the review checkout. Its digest matches both updated patch constants. At fadcafc, only three fixture references changed from “<vehicle-name>” to “Test Vehicle”: record construction, its expected payload value, and a failed-delivery test input. The old digest matches fadcafc’s parent. This re-lock adopts no additional patch content.

No dependency version, go.sum entry, module graph or implementation source changed. No copied or adapted implementation or new attribution marker appears in the diff. No TeslaMate source was opened.
