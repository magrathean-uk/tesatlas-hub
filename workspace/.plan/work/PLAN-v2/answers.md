# G's answers at the reset scope gate (8 November 2026), verbatim

1. Q: Plan v2 scope (Hub paused, App shipped at 6.5 with 6.6 drive recording unverified, Home Assistant pinned to a retired Hub profile). What should plan v2 cover?
   A: "woudl be great if you can create 1 plan for the hub (and all its subs) and 1 for the app (v7)"

2. Q: What counts as 100 percent for plan v2? (Tags, publishing, App Store submission and VPS changes stay with G.)
   Options offered: Hub beta beside TeslaMate (recommended) / Hub replaces TeslaMate / Hub code complete.
   A: "hub beside TM, but we must be cautious, we cannot use legacy token at two instances for long as it can trigger a revoke. "

3. Q: Goal 2 (the clean-room Hub build) is paused: parts E, K, S and M accepted in the lab, V1 not accepted, nothing admitted into hub/, qualification-control redesign (M2P-247 to 249) in progress. How should it restart?
   A: "Resume, trimmed": keep the clean-room rule for Hub code and the accepted parts; finish V1, admit the parts into hub/, then the remaining Goal 2 groups; cut the control redesign back to what each part needs; two failed approaches on a target still stop and come to G.

Orchestrator ruling (auto, from G running /plan reset in Claude Code): the Plan Creator governs both plans; the Codex-lead model in docs/development/MASTER_PLAN.md and the Claude-manager model in AGENTS.md and CLAUDE.md end when G approves plan v2.

# Round 2 (8 November 2026, after the plan drafts), verbatim choices
4. Q: Hub plan, token rule: during the beta beside TeslaMate, how should the Hub talk to Tesla?
   A: "Own login, short windows": the Hub uses its own separate login, with live collection only in short windows G approves, each with a rollback; otherwise the Hub imports read-only from TeslaMate's database.
5. Q: App v7 Hub client: restore the App's own removed client from git history (about 67k lines) or rewrite it?
   A: "Restore and port (Recommended)": restore and port it to the frozen Hub profile, with a check that none of it is source-project code.
6. Q: Where should the Hub beta run beside TeslaMate?
   A: "This Mac (Recommended)": this Mac plus the macOS 13 test guest; Linux and Docker after the beta; no VPS change.
7. Q: Which deletions do you approve?
   A: both: "3 empty workspace folders" (src/, sites/, child-local-files/ to the Trash with a manifest) and "App phone diagnostics file" (app/runtime/forward/n02-field-diagnostics/teslatlas-field-diagnostics.json removed in a new commit and allowlisted; history untouched).
Defaults stated to G with the questions and not objected to (confirmed again at plan approval): G2-7 enrichment and non-beta G2-5 items to BACKLOG, G2-10 stays; MASTER_PLAN.md frozen as the product definition, status moves to .plan/; the Mac direct download goes to the App BACKLOG, 6.6 phone acceptance and the URL and name checks stay in App M01; on a Hub revoke the App stops syncing and keeps its local copy until unpair or Full Reset; the legal generator stays untouched and its 2 failing tests stay with G.
