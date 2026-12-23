# Brief M04-T12 (repair, finish) - answer to your question, then complete the repair

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` first. Your repair of six points is committed at 16f4af51 in `/Volumes/4TB/dev/worktrees/hub/M04-T12` (brief: `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/M04-T12-repair.md`; your notes and evidence in `/Users/owner/dev/source/teslatlas-service/.plan/work/M04-T12/`). You stopped on a question; the lead's answer:

Yes. Timing-only updates to `src/collection/tesla_stream/read_loop_tests.rs` and `src/collection/tesla_stream/session_tests.rs` are in scope, and so is any other test file of `src/collection/tesla_stream/` and `src/collection/collector/tests/` whose expectations your six points change. An expectation may only change where one of the six rulings changes the behaviour; say which ruling for each.

Then finish without stopping again for a scope question of this kind (a test file of the modules you changed is always in scope): make the updates, run the verify list of the repair brief in one lane entry (your queued job `M04-T12-repair-verify-1` may already have run: read its result first), fix what fails, commit, and write the RESULT with the commit and, for each of the six points, the test that fails without it.
