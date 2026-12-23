## RESULT REV-M02-T01
status: done
summary: verdict: changes-required
reviewed: b98d85f7283063451e1dee206d8e6c4c4fe786e7
The supplied SHA-256 matches the main checkout, frozen worktree and commit blob. All 35 round-one items reviewed.
changes: none; read-only sandbox, findings returned inline
verification: shasum, commit-blob check, test -s and clean worktree check PASS; design 344 lines; static review completed; clean-development doctor FAIL; auxiliary heredoc blocked by sandbox; no builds or tests
risks: storage diagnostic reported GUI environment, DerivedData routing and lifecycle-lock failures; no repairs attempted
questions_for_g: none
### Findings

Round-one counts: **28 fixed, 6 partly fixed, 0 not fixed, 1 unchanged because no change was required.** R identifiers follow review-r1-answers.md. Design references below identify `.plan/work/M02-T01/design.md`.

| Finding | Status | Assessment or required change |
|---|---|---|
| R1-R4 | fixed | Production replacement citation, persistence/load classification, removal classification and Mac invocation boundary corrected at design.md:45, :73, :78 and :86. |
| R5-R9 | fixed | SQL/carrier removal, diagnostic callers, recovery export, backup/restore and manual/guided imports are explicitly covered at design.md:67, :76, :80, :81 and :86. |
| R11-R17 | fixed | Fleet paths, migration trigger, negative coverage, controlled credential origin, envelope publication, recovery admission and raw-loader admission specified at design.md:30, :42, :75, :79, :80, :85 and :87. |
| R19 | fixed | Sleep-aware deadline, boot identity, watermark and elapsed-time drift checks address the original rollback findings at design.md:150. |
| R21-R22 | fixed | Send-boundary permits, stream cancellation, bounded exchange settlement and persistent API supervision specified at design.md:160, :169 and :210. |
| R24-R27 | fixed | Cross-origin unresolved receipts, retained lease capability, Closing/import exclusion and proposed row-level reconciliation specified at design.md:186 and :227. |
| R29-R30 | fixed | The originally named missing files, module roots, database handle and manifest now have owners at design.md:326. |
| R32-R34 | fixed | Replay/race assertions, proposed M03-T04 transfer, binary acceptance command and release-note ownership supplied at design.md:296, :302, :315 and :332. The DoD transfer remains for the manager to adopt. |
| R28 | unchanged | No change required. The revised sheet still quotes no source code. |
| R10 | partly fixed | [design.md:211](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:211): Moving exchange into the Hub fixes token admission, but standalone `setup` cannot obtain the supervisor’s process-local authority. Resolve N3 below. |
| R18 | partly fixed | [design.md:98](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:98): Exact approver G is enforced; the ledger-match digest construction remains undefined and apparently circular. Resolve N1. |
| R20 | partly fixed | [design.md:143](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:143): Missing/broken evidence fails closed, but a valid earlier state-and-ledger pair remains chain-valid and can forget consumption. Specify an independently retained consumption anchor or mandatory trust-epoch invalidation on restoration, and test valid-prefix rollback. |
| R23 | partly fixed | [design.md:102](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:102): Signed host binding is present. Concurrent issuance, alternative ledger histories and unbounded host clock offsets still defeat exclusion. Resolve N2 and the ruling flag below. |
| R31 | partly fixed | [design.md:331](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:331): T08 omits `OnboardingWindowControllerEntryTests.swift` and `OnboardingWindowControllerOwnerTests.swift`, which exercise the token-based sign-in interface being replaced, at source lines 498 and 219 respectively. Assign both to T08. |
| R35 | partly fixed | [design.md:285](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:285): T08 precedes T06 and specifies removal, but has no explicit acceptance assertions or verification selector. Add checks proving no source-key extraction/transport/file creation, working guided/manual history import, and code-only sign-in. |

**New problems**

- **N1 - Grant digest construction:** [design.md:98](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:98) embeds `ledger_entry_digest` in the body, while :112 puts the full body digest in that ledger entry. Computing the entry digest over the complete entry would create a self-reference. Define exact, non-self-referential hashing preimages, or remove the embedded entry digest and match the signed sequence/body digest instead. Add round-trip and tampering assertions.
- **N2 - Issuer atomicity and ledger identity:** [design.md:102](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:102) permits a supplied ledger path and specifies no issuer-wide lock. Two processes can both pass the overlap check before either appends; a copied earlier ledger also passes the stated header/chain checks. Bind issuance to one canonical ledger identity, serialise validation through append/sync/sign/publication under one exclusive issuer lock, and define rollback detection and recovery. Keep a durable reservation when grant publication fails.
- **N3 - Positive operator path is missing:** [design.md:211](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:211) opens a process-wide gate only through the supervisor, whereas :31 requires the separate `setup` command to use it. Existing `setup` also takes the data-directory lifetime lock held by `serve` (`src/application/main/dispatch.rs:374`, `migration.rs:9`). Specify a service-owned local execution path for exchange/discovery, with operator commands forwarding bounded code material and sharing the service’s authority. Allocate its files and prove the positive Closed-service → Open-window → own-login sequence while the API remains available.
- **N4 - Intermediate compilation promise is unsupported:** [design.md:336](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:336) preserves clap structures, but T02 removes raw-token setup entry points in `fleet_setup.rs` while untouched `dispatch.rs:658` still calls them until T10. Specify refusal-only compatibility shims through T10, with any later removal assigned to T02, or revise the integration boundary so no uncompilable intermediate admission is required.

**Flagged rulings**

- **Ruling 1 is technically insufficient without a bounded common clock assumption.** [M02-T01-r2.md:10](/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M02-T01-r2.md:10), implemented at [design.md:117](/Volumes/4TB/dev/worktrees/teslatlas-service/ro-REV-M02-T01/.plan/work/M02-T01/design.md:117): Signed, non-overlapping UTC intervals do not guarantee non-overlapping execution on independently offset clocks. A guest already fast by more than the fixed gap can open a later grant while the Mac’s earlier grant remains active; stable offset passes the watermark/drift checks. Retain the agreed single-issuer design, add a verified clock-error bound against a common time authority before activation and during execution, fail closed when unverifiable, and size the gap for that bound and settlement allowance.
- No other manager ruling identified as technically unsound. The 1Password → `op-cached --path` custody choice uses the helper’s internal private cache and is consistent with the stated storage rule.
