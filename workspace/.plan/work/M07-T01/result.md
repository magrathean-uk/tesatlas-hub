## RESULT M07-T01
status: done
summary: I corrected decision.md (revision 2) for every point in the REV-M07-T01 review. The status table is unchanged and the reviewer confirmed it. The DEC-003 answer is now "yes", and the post-handover freshness gap is now stated as a fact, no longer as something an import rotation fixes. My recommendation (Option A) sits next to the reviewer's (Option B), each with its consequences for App v7 and the Hub plan. The proposed DEC-005 entry needs approver G.
changes: .plan/work/M07-T01/decision.md
verification: test -s .plan/work/M07-T01/decision.md - pass (84 lines, no em dashes). I checked the review's claims in source with sed and rg at hub@734fc0a; all of them hold. No builds, servers or test suites.
risks: The 1.4 recovery after a 422 (re-bootstrap) is inferred, because the 1.4 profile does not name a recovery. The current-hub walkthrough passing on a 1.3.0 Hub is inferred from the schemas and was not run. The signing-keys profile_id mismatch (item 3) can break a strict 1.4 client, and I do not know whether the App validates strictly.
questions_for_g: Should App v7 H1 freeze on 1.4.0 now and gate the TeslaMate-to-Hub handover on 1.5.0 (Option A, recommended)? Or should it wait until the 1.5.0 catch-up design is settled and the Hub serves it (Option B, the reviewer's)? Option B keeps "a drive collected live after handover appears in the App" inside H1, but it blocks App M02 on Hub work that is not built yet.
### Findings
| Profile | Verdict | Key evidence |
|---|---|---|
| hub-http-v1 1.2.0 | retired as the advertised revision; its keys survive as 1.3.0 aliases | src/api/server.rs:106, :1477; protocol/profiles/hub-http-v1/1.3.0/profile.json:230 |
| hub-http-v1 1.3.0 | served | src/api/server.rs:106, :1477; tests/discovery.rs:199 |
| hub-sync-v1 1.3.0 | served (status field says candidate) | src/api/server.rs:101; hub_sync_v1.rs:213-216 |
| hub-sync-v1 1.4.0 | served (status field says candidate) | hub_sync_v1.rs:12, :217-220, :755-921; tests/hub_sync.rs:63 |
| hub-sync-v1 1.5.0 | candidate, not served (any other header gets 406) | hub_sync_v1.rs:209-223; 1.5.0/profile.json:263 |

DEC-003 answer: yes, the condition is met. When the client is already at the current head, it gets a no-op and nothing is resent. In every other case 1.4.0 resends unchanged data:
- **One head behind, normal case:** the delta also carries unchanged context rows for every drive or charge it touches (physical_delta_compare.rs:76-90, physical_delta_pack.rs:542-546).
- **Two or more heads behind, or the delta was never built:** a 409 response with every chunk of the head (hub_sync_v1.rs:851, :884-921).
- **Retention expired:** a 422 unknown_base_receipt, followed by a full re-bootstrap (inferred) (physical_v3_admission.rs:915, :1199; hub_sync_v1.rs:808).

1.5.0 does not cut this cost: any base that is not the current head still gets a full replacement (live-sync-wire.md:20). What it adds is a way to deliver drives collected live after handover. Under 1.4 alone those drives never reach the App (inferred from live-sync-wire.md:42-43).

Corrections from the review:
- The one-head-behind delta carries unchanged context, not changed rows only.
- A delta has no separate expiry: when the base expires, the Hub answers 422.
- Stale item 4 is now "naming only, the check still passes".
- The next-import-rotation inference is withdrawn.
- The live-sync-wire.md paths are fixed to hub/.

Stale claims: 13 items for M07-T02 and M07-T03, listed in decision.md section 3.

Three of them matter most:
- The sync 1.3.0 and 1.4.0 status fields say candidate, and http 1.2.0 says served.
- Signing keys always carry profile_id 1.3.0, but the 1.4.0 schema requires 1.4.0.
- DEC-003 conflicts with MASTER_PLAN.md:388.

Home Assistant still pins the retired hub-http-v1@1.0.0.
