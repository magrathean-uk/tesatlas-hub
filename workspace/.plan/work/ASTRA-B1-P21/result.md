## RESULT ASTRA-B1-P21
status: done
summary: Both PRs are real defects at `deb0b194` and still present on main `259bf7dd`. Neither PR collides with main or the branches still to land; no pending branch touches the files they change. PR 24's new test shares the process-wide limiter and can fail `c7_t62_seed` in a parallel run, so it must isolate the limiter first. Issue #15 is real: fix before 1.0 (not needed before the owner's Mac install). Issue #32 is real: backlog.
changes: `~/dev/source/teslatlas-service/.plan/work/ASTRA-INTAKE/b1/part-21.md` (45 lines), plus `progress.md` under `.plan/work/ASTRA-B1-P21/`
verification: none (read-only review; no builds or tests run). Writing the file used a bash heredoc, because the Write tool was disabled.
risks: PR 18's range check is not yet confirmed against the programme spec C9 R35, which I could not see. PR 18 should also be checked on a real tile for out-of-range cells. The Linux Clippy baseline already exits 101, so the lead should judge Clippy on the Mac against main.
questions_for_g: Source-build address lookup default (issue #15): I recommend off by default with no public provider. Until the owner decides, correct the privacy notice to say what source builds do today. This is the owner's call.

### Findings

| PR | Severity | Verdict | Reason |
| --- | --- | --- | --- |
| 18 | low (Astra: medium) | land | Real, minimal, correct; reachable only with a corrupt or non-clean tile. |
| 24 | medium | land-with-change | Real and correct. Required change: call `isolate_global_limiter_for_test()` before `Geocoder::new` in the new test (Copilot's point, valid). |

Issues:
- #15: real, medium is slightly high; fix before 1.0.
- #32: real, low; backlog.
- P21-F04 (no issue opened): not demonstrated; backlog until measured.

PROOFS
18 bb91ac081e65f294c10e63c6e5f81903b3567b76 0b4202f7cda3c5ed17c00b83a1385786a708da7c lib=p21_f01 lib=b3_c9_s
24 b1147c82e936c15e038e9599d6bf67b6db566c83 615ac895c4edc83d25ff8c75a12b9d49bc318f88 lib=p21_f02 lib=c7_t62_seed
