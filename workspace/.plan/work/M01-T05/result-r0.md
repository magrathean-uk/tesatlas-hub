## RESULT M01-T05
status: blocked
summary: LABI contains transfer records but none of the 66 admitted source files. No product files copied. Part counts: E 5, K 4, S 39, M 21; union 66. Four commit SHAs: none, per placement instruction.
changes: /Volumes/4TB/dev/lab/teslatlas-v7/v7/G2-4/M2-prep/integration/admitted-M01.sha256
verification: Consolidated manifest written; SHA256 51a56eb6a31e7b89d6e2a98256d2aaaacdb0b0a684ceccdee7ef2cf6002e93c3. shasum -a 256 -c failed in LABI and the worktree. Cargo check not run because admission stopped. Worktree remains clean.
risks: Transfer receipts identify mirrors/m2demo/hub as the candidate, outside the permitted read scope.
questions_for_g: May admission read /Volumes/4TB/dev/lab/teslatlas-v7/mirrors/m2demo/hub as its source?
