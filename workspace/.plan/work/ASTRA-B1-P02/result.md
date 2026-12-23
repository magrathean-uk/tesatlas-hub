## RESULT ASTRA-B1-P02
status: done
summary: Both PRs are real, still present on main (src/auth unchanged since deb0b194), and correct apart from one change each.
  #23 must trim the access token before reading `azp`, or a whitespace-padded owner token accepted today is refused (Copilot is right).
  #36's only proof is a Linux-only ignored probe that prove.sh cannot run on the Mac; it needs a portable failing test commit (named in the report).
  No open issues; P02-F03 goes to the backlog. Both owner questions are rules the lead can set; drafts are in the report.
changes: .plan/work/ASTRA-INTAKE/b1/part-02.md (workspace); .plan/work/ASTRA-B1-P02/progress.md
verification: none (read-only review; no builds or tests run)
risks: #36's PROOFS line will report "no test matched" on the Mac until the writer adds the portable test commit and swaps the SHA pair; int/M09 (unmerged Fleet sign-in branch) rewrites `send` in src/auth/credential_sign_in/exchange.rs, and merging it carelessly would drop half of #36's fix; whether the owner's real source token has `azp` = `ownerapi` or none is not yet verified
questions_for_g: none
### Findings
| PR | severity | verdict | reason |
| --- | --- | --- | --- |
| #23 | medium | land-with-change | Real gap (pinned issuer, foreign `azp` passes take-over); call `parse_jwt(trim_token_whitespace(...))` in src/auth/source_token_row.rs and add a whitespace-padded `ownerapi` test case. |
| #36 | low | land-with-change | Real custody defect at src/auth/legacy_auth/wire.rs:247 and src/auth/credential_sign_in/exchange.rs:213,229; fix is correct and cheap; add the portable test `owner_code_request_body_is_built_at_its_exact_length` as a new test commit for the Mac proof. |
Issues: none open for part 02. Questions: Q1 (5xx/429 after rotation) is a lead rule: keep releasing the input and record the assumption in the security model. Q2 (`azp` coverage) is a lead rule: refuse explicit foreign or malformed values, accept an absent claim, and confirm against the owner's real token on the lab Hub.
