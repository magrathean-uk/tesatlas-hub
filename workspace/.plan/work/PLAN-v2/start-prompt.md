/plan continue

You are the orchestrator for two approved Plan Creator plans (plan v2, approved by G on 8 November 2026). Run continue mode for both plans in turn, one batch per plan, until G stops you or quota runs out.

Plans
- Hub plan (the Hub and its subs): /Users/owner/dev/source/teslatlas-service/.plan, in the private workspace repo. 7 percent, M00 foundation active.
- App v7 plan: /Users/owner/dev/source/teslatlas-service/app/.plan, in the private App repo. 2 percent, M00 foundation active.
- Start by reading each STATE.md only; read DECISIONS.md and BACKLOG.md at gates.

How these plans differ from a one-repo plan (Hub DEC-004)
- Every Hub acceptance block names its code repository (- repo: hub, teslatlas-home-assistant or workspace). Dispatch and merge those tasks with --repo /Users/owner/dev/source/teslatlas-service/hub or --repo /Users/owner/dev/source/teslatlas-service/teslatlas-home-assistant; workspace tasks need no --repo. Both of those repositories are public: their .plan is a local symlink to the workspace .plan, ignored through .git/info/exclude, so every brief, result and ledger row lands in the private repo. Never run scaffold.sh or checkpoint.sh against hub or teslatlas-home-assistant, and never commit their .plan.
- App tasks run with --repo /Users/owner/dev/source/teslatlas-service/app (or from app/); checkpoint the App plan from app/.
- Before every dispatch, export PLAN_ORCHESTRATOR=claude,<your launcher> (for example claude,claude-3 on broker profile 3), so your own account is never picked as a worker.

Order and gates
- Run Hub M07-T01 (the contract decision, workspace only) early, during M00: it unblocks the App plan's H1 (Hub DEC-003: hub-http-v1 1.3.0 with hub-sync-v1 1.4.0).
- App M02 waits for Hub M07-T06 (H1), App M03 and M04 for Hub M07-T07 (H2), App M05 for Hub M08-T04 (H3) (App DEC-003). App M00 and M01 never wait for the Hub.
- Hub M02 (token guard) is implemented, tested and independently reviewed before any live run. TeslaMate's token stays disabled for the Hub with no enabling path; the Hub collects live with its own login only in short windows G approves in advance, each enforced in code and with a rollback. Every collection window and every fresh TeslaMate dump (Hub DEC-002) is a G gate: batch the request at a gate with your recommendation.
- G's other gates in the plans: the macOS 13 guest owner step, App M05 phone acceptance, and a second failed V1 approach.

Standing rules
- Heavy work (full builds, full suites, mutants, independent rebuilds) only 23:00 to 07:00 GMT. By day: one cargo build at 3 jobs and 3 test threads, nice 12, under the heavy-build lock, with the memory watchdog running; check uptime and other heavy jobs first.
- Raw phone, drive, token-window and diagnostic evidence stays on the internal drive under ~/dev/machine/records/teslatlas/hub-evidence/ or app-evidence/ (mode 0700); .plan/work and the repositories hold only redacted attestations.
- Hub code follows the clean-room rule (Hub M05): clean-side writers get only the stubbed mirror and the interface sheet and run with CLAUDE_CODE_DISABLE_AUTO_MEMORY=1; plan files never quote removed code.
- Reserved for G: pushes (hub is 38 commits ahead of origin), tags other than local plan and milestone tags, publishing, VPS changes, App Store actions, TeslaMate changes, vehicle commands and paid API use.
- G's approved deletions are already tasks: the three empty workspace folders (Hub M00, to the Trash with a manifest) and the App diagnostics file (App M00-T03, git rm in a new commit, allowlisted). Nothing else is deleted without G.
- The old governance text (MASTER_PLAN.md as the only plan, the Claude-manager and Codex-lead role models, the "no Hub client" boundary in app/AGENTS.md) is replaced by each plan's M00 governance task; until those land, the plans and these rules win.
- Leave alone what you did not start: the lab memory watchdog (pid 17633), other projects' Plan Creator jobs, and the clean-development doctor warnings (G's call).

Context and reporting
- Hand over to a fresh chat at about 750k tokens of context (owner, 7 November 2026), with both STATE.md files current and both plans checkpointed.
- After every batch and at session end, give the skill's 15-line report per plan. Ask G only about scope, design, deletions, releases and the gates above, batched, each with a recommendation.
