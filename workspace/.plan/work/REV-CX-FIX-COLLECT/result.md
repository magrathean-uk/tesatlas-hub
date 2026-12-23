## RESULT REV-CX-FIX-COLLECT
status: done
summary: Completed one correctness pass; all four batches require changes. Full report: .plan/work/REV-CX-FIX-COLLECT/findings.md.
changes: .plan/work/REV-CX-FIX-COLLECT/findings.md; .plan/work/REV-CX-FIX-COLLECT/progress.md
verification: PASS - frozen git show/diff/grep inspection and all twelve gh issue reads; no builds or tests run, as instructed.
risks: Findings established by source tracing, without runtime reproduction.
questions_for_g: none
### Findings
FIX-B3 d84205dc: changes required. src/collection/collector/streaming.rs:617 - window closure during a per-car final drain still drops the refused frame and unwritten tail.
FIX-B3b ca71305e: changes required. src/collection/tesla_stream/session.rs:1359 - credential admission can complete after quiet stop and resume the subscribe write while cleanup remains pending.
FIX-B4 37a88204: changes required. src/collection/collector/projection.rs:1325 - a newer battery group is still discarded when the reply's maximum group timestamp decreases.
FIX-B5 f53e42bf: changes required. src/import/source_db/reader/schema.rs:9 - snapshot setup and ordinary page reads lack client deadlines and can hang against a live, silent peer.
