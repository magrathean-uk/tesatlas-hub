## RESULT PROP-M01-T11-gaps
status: done
summary: G-INVALID-PAIR-VECTOR: option B. The coordinator generates one authenticated invalid OLD-T1 pair on the dirty side at hub@734fc0a, as a new fixture file with provenance; stage B wires only the candidate-2 arm to it; the existing vectors file stays byte-identical. Option C (ledger or spec amendment) is the fallback.
G-DIAGNOSTIC-INTEGRITY: split it. Stage B fixes the 8 Legacy-only tests in diagnostics.rs; no storage or new interface is needed. A ledger amendment, citing R68, E-A9 and C5-X8 :79, records the 4 Fleet-dependent tests until a C10 erratum specifies a recorded Fleet witness.
Details, grant texts, acceptance and stop rules are in .plan/work/PROP-M01-T11-gaps/proposal.md (71 lines).
changes: .plan/work/PROP-M01-T11-gaps/proposal.md, .plan/work/PROP-M01-T11-gaps/notes.md (both new)
verification: none (read-only; no cargo); proposal is 71 lines, under the 90-line cap
risks: Item 2 depends on reading C5-X8 :79 against sheet :213; the DEC must state that reading, or M01-T12 may judge every pair to need integrity evidence. Until the witness erratum lands, `doctor` reports `fleetCollectionScopes` failed on collecting Fleet Hubs, a product-visible gap to close before release. FENCE-PROP-001: I read two short ranges of the writer-read-fenced credential_pairs.rs; nothing from them is used in the grant text (see notes.md).
questions_for_g: none
### Findings
- CT53 needs a real ciphertext that production OLD-D authenticates and R48 classes as `old_pair_invalid`. No such vector exists: `ciphertext_cases` holds 5 valid cases only.
- DEC-067 item 4 cannot be done as worded. V1 seals only the new HCEV layout (C10 :327-342), and the old encrypt side is removed (C10 :177, :1171).
- The pre-upgrade format is not in the inputs: OLD-D is opaque (C10 :93, :1170). Both attempts guessed the layout and failed their self-check (a-bin-13 and a-bin-14, `fixture_vector_format_unverified`).
- 8 of the 12 diagnostic failures are Legacy-only. diagnostics.rs:389-405 makes admission and validity require an auth row that is `collecting` or `api_refused`. C5-X8 :79 instead reads "decryptable" as "header-readable".
- The 4 Fleet tests need a recorded scope or integrity result. `credential_pairs` and `credential_format_state` (C10 :374-470) have no such column, so closing them needs new storage, which falls outside stage B.
