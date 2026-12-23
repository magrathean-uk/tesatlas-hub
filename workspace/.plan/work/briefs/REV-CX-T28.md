# Brief REV-CX-T28 - Tier A review of the repair scheduler and owner-channel controls (M03-T28a, T28b)

Hub repository /Users/owner/dev/source/teslatlas-service/hub. Frozen at task/M03-T28b-t28b 9448ba2a; the change is `git diff 65984b83...9448ba2a` (the scheduler and the owner-channel verbs on top of the repair chain M03-T27a-e, which REV-CX-T27 reviews separately). Author notes: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T28a/notes.md and M03-T28b/notes.md; design .plan/work/DESIGN-M03-T27-SPLIT/design.md, sections T28a and T28b. The lead's lane: check and clippy clean; broken_drive_repair_ 76, runtime::operator 42, handback 58, the real-binary journey and service_cli pass.
Read with git show, git diff and git grep. Do not check out, switch branches or build.

Correctness and fence only, no style. Report P1 and P2 defects with file, line and a concrete failure. Focus: every new verb is admitted only on the authenticated owner channel with the existing authority checks; no verb can run during an import, a hand-back, a backup or an open window when the design defers it; automatic runs stay off until a stored on; the scheduler's catch-up, backward-jump guard and backoff cannot run twice or skip forever; no vehicle command is reachable.

Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-T28/findings.md with verdict approve or changes required.
