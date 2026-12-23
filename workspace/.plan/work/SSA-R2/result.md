## RESULT SSA-R2
status: done
summary: Findings 1 and 3 (OPEN) and the new P2 are fixed in 6297435b, plus 4f3ad9ab (a method rename). Each is pinned by an ssa_r2_ test that fails by assertion on d0febced.
Finding 1: the service's stop deadline reaches the collector's slot at the request, not after the supervisor's step.
Finding 3 and the new P2: the stop record's start uses the queued frames' own times (queue read ahead, order kept), and control-only queues add nothing.
Lane check 1 died from my foreground launcher (SIGTERM, not a lane timeout); check 2 is the one complete run. Notes: .plan/work/SSA-R2/notes.md (workspace .plan).
changes: src/runtime/operator/authority.rs, src/runtime/operator/tests.rs, src/collection/collector/streaming.rs, src/collection/collector/owner_supervision.rs, src/collection/collector/tests/stream_evidence_b2.rs, src/collection/collector/tests/loop_drain.rs
verification: lane check 2 on 4f3ad9ab: cargo check --locked --all-targets pass; clippy --all-targets -D warnings pass; lib tests ssa_r2_ stream_stop_allowance_ stream_pace_ tesla_stream live_delta_ handback runtime::operator 315 pass, 0 fail; bin stream_stop_allowance_ 1 pass; the four gates pass. Base proof with the fix files at d0febced: the three finding tests fail, the order guard passes.
risks: Reading ahead holds a queue's events in memory at the final stop (bounded by the channel's capacity). The service's stop now locks the slot's mutex briefly on the requesting thread. A step already running can restart a collector that exited; that run gets the deadline before its signal.
questions_for_g: none
