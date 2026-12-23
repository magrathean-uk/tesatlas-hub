# M0.6 Swift compiler baseline repair

## Trigger

The iOS 27 focused test for M1a stops before any M1 test runs:

```text
SettingsViewModel.swift:1161,1180,1191: Declaration is only valid at file scope
SettingsViewModel.swift:1196: Expected '}' in class
```

M1 candidate `3069b10799db3014b2d29a84343164d541b66c60` does not change this
file. Its source class ends at line 1159 and an extension begins at 1162 without
the class-closing brace.

## Bounded fix task

- Base: current clean `7cc0dfc1412c32a521bb9bab175d968f1ee8b61e`.
- One Luna/max worker; Gemini Pro/high independent review; Sol/max then Gemini
  Pro/high final approvals.
- Owned: `Teslatlas/Features/Settings/SettingsViewModel.swift` and a focused
  test only if required to prove syntax/lifecycle.
- Forbidden: Hub, all networking, M1 files, unrelated formatting, and product
  behaviour changes.
- Fix only the missing syntactic class closure. If evidence shows a different
  cause, stop instead of broadening scope.

Dispatch only after M0.7 accepts the two fixed app-test scripts. The current
Fleet validator rejects shell scripts; passing `python3` a shell file is not a
valid test execution.

## Required proof

1. Save the clean-base iOS 27 compiler failure receipt.
2. Apply the one-line repair in a scheduler worktree.
3. Pass:

```text
Scripts/ci-test-swift.sh -- -only-testing:TeslatlasTests/LocalIntelligenceSnapshotTests
Scripts/run-lightweight-tests.sh
git diff --check
```

4. Confirm the candidate diff contains no file outside the literal owned list.
5. Integrate only after the normal independent and final reviews.

M1 recovery must then rebase/cherry-pick its frozen candidate onto the accepted
M0.6 integration tip and rerun the same complete gate.
