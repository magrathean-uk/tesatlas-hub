# M1a candidate recovery card

## Status

**PAUSED. Do not dispatch.** The former Fleet task is no longer inspectable in
this checkout, and the required current iOS 27 receipt is not available here.
Restore and verify the scheduler before any candidate recovery.

Original task paused after a malformed Luna final receipt. It did not merge.
Candidate: `3069b10799db3014b2d29a84343164d541b66c60`.

Known local proof:

- Rust focused test: PASS, 5/5.
- Original candidate remains isolated from app branch.
- Swift focused test: no current authoritative result.

## Fresh task

Use a new `teslatlas_luna_max`, one-candidate task only after M0.6 accepts the
compiler repair. Its base is that accepted M0.6 integration SHA, not `7cc`.
Bind the same M0.2 receipt, the accepted M0.7 controller SHA, and sibling deny
`hub`.

Worker instructions:

1. Verify candidate object `3069b10799db3014b2d29a84343164d541b66c60` and its
   parent is `7cc0dfc1412c32a521bb9bab175d968f1ee8b61e`.
2. Cherry-pick that one commit onto the accepted M0.6 base. Do not extend its
   product scope. Resolve no conflict by hand: stop if one occurs.
3. Run the commands below. On any failure, stop without integration.
4. End with exactly this JSON object in the final message, and nothing after it:

```json
{"response":"provider=...; model=...; reasoning=max; commit=...; changed_files=...; tests=...; known_failures=...; residual_risks=..."}
```

The final object is mandatory because the prior result completed code work but
failed the controller's deterministic receipt gate.

## Owned / forbidden paths

Reuse the original M1a owned list. Forbid `../hub/**`,
`Teslatlas/Networking/**`, `teslatlas-core/src/**/*hub*`, and `.github/**`.
No new code path is allowed. Reviewers must compare the new candidate diff
against both the base and `3069b107` and reject any semantic change.

## Acceptance

```text
cargo test --manifest-path teslatlas-core/Cargo.toml --locked
Scripts/run-lightweight-tests.sh
Scripts/ci-test-swift.sh -- -only-testing:TeslatlasTests/LocalIntelligenceSnapshotTests
git diff --check
```

Only after these pass: Gemini Pro/high independent review, then Sol/max and
Gemini Pro/high final approvals, then controller integration. Terra is fallback
only if Gemini cannot review.
