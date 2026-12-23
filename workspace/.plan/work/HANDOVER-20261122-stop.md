# Tesatlas Hub passover, 22 Nov 2026 08:45 GMT (development stopped for G's folder restructure)

G, via the manager: <owner asked for development to stop before a folder restructure>. Development is stopped; nothing runs. Paths below are relative to the workspace repo root unless they start with `~`.

## Where it stopped
- Hub main e593e208 is on GitHub (`magrathean-uk/tesatlas-hub`, public): drive grace, stream pacing, the old-schema start fix, the egress window-end fix, collection without waiting for the publication gate (COLLECT-GATE, PG-2) and normal process priority for the Hub service (HUB-PRIORITY). Hub 97% (`.plan/STATE.md`).
- Installed on G's Mac: 836529ed (05:01 GMT 22 Nov), serving, schema 83, data 2.3 GB. It does not yet have COLLECT-GATE, PG-2 or HUB-PRIORITY (the 09:15 install was stopped with the rest).
- Car side: no windows after window 24 (it closes by itself at 09:15, up to 10:15 if a drive runs past its end). TeslaMate on the VPS records as always (last position <time>). Grants 25b, 26, 27b, 28 and 29 are signed but nothing opens them.
- 38 hub branches are not on main (list: `~/dev/machine/records/tesatlas/20261122-stop/hub-unmerged-branches.txt`). They are local only and in the bundle below; none is public (unreviewed work stays off the public repo).
- The workspace repo's GitHub remote `magrathean-uk/teslatlas-workspace` is archived (read-only), so the workspace (561 commits) could not be pushed. Full bundles: `~/dev/machine/records/tesatlas/20261122-stop/workspace-all.bundle` and `hub-all-branches.bundle` (verified). G decides: unarchive that repo, or create a new private one, then push.

## Lane state (branch, where it stood)
- Reviewed by Codex with changes required, repair round stopped before it changed code: M03-T27b..T28c chain (tip `task/M03-T28c-t28c`; findings `.plan/work/REV-CX-T27/findings.md`), WGE-a/b (`task/WGE-b-wgb`; `.plan/work/REV-CX-WGE/findings.md`), NOW-1/2 (`task/NOW-2-n2`; `.plan/work/REV-CX-NOW12/findings.md`), STREAM-STOP-ALLOWANCE (`task/STREAM-STOP-ALLOWANCE-ssa`; `.plan/work/REV-CX-SSA/findings.md`), CC-1..3 (`task/CC-3-cc3`; `.plan/work/REV-CX-CC/findings.md`), ISS106a-c (`task/ISS106c-c`; `.plan/work/REV-CX-ISS106/findings.md`). Briefs for each repair round: `.plan/work/briefs/*-FIX.md` (re-dispatch as they are). The empty FIX branches can be deleted or reused.
- Not yet reviewed: M03-T28a/b (`.plan/work/briefs/REV-CX-T28.md` ready); M03-T28c app tests (BrokenDriveRepairTests, HubLocalizationTests) need G at the Mac.
- Parked: CHARGE-SEGMENT-ENERGY (`task/CHARGE-SEGMENT-ENERGY-cse`), replaced by CC-1..3 (design `.plan/work/DESIGN-CHARGE-CONTINUITY/design.md`).
- Designs adopted, not started: PUBLICATION-GATE PG-1, PG-3..5 and GAP-1/2 (`.plan/work/DESIGN-PUBLICATION-GATE/design.md`); backlog items in `.plan/BACKLOG.md` (EGRESS-GATE-DEADLINE, HANDBACK-QOS, READYZ-COST, REPAIR-RECEIPTS, HANDBACK-PEAK-DISK, STORAGE-T3b-d post-1.0).

## Next, after the folders have moved
1. Re-point the tools: the job scripts are copied to `~/dev/machine/records/tesatlas/20261122-stop/scripts/` (lead check, suite and app-class runners, install, window chains, drive and charge compares); fix their absolute paths to the new layout.
2. Restore the workspace remote (G's choice above) and push; push the 38 hub branches to a private home.
3. Re-dispatch the six repair rounds (`.plan/work/briefs/*-FIX.md`), then the last Codex re-checks, then one integration, suite and install in a window gap (with COLLECT-GATE, PG-2 and HUB-PRIORITY already on main).
4. Re-issue windows with drive grace (the window key needs G's Touch ID once its cache is gone); with grace, windows need 1 h 15 min between a signed end and the next start.

## Waits on G
- Workspace remote: unarchive `teslatlas-workspace` or create a new private repo.
- The live takeover from TeslaMate (M09-T07) and the release stay G's.
- App tests for M03-T28c need ten minutes at the Mac.

## Lessons kept
- A /private/tmp TMPDIR needs `chgrp staff` (DAY-RULES rule 17). Codex dispatches use `--repo .`. hostload refuses new slots above load 24, night included. With drive grace, the issuer counts a window to its end plus the grace when checking overlaps. App test hosts block while G is away.
