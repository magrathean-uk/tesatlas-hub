## RESULT INV-ops
status: done
summary: Hub runtime is a read-only, loopback-published container and a hardened systemd unit, both in hub/packaging and hub/compose.yaml. Nothing in the slice records where the Hub runs today. Goal 2 development was paused on 8 November 2026. Contradictions: refresh owner and backup encryption wording.
changes: .plan/work/INV-ops/notes.md (new)
verification: clean-development doctor: all ok, 5 WARN dot-folders; sh -n on 6 packaging scripts: pass; git cat-file -t on 5 cited hub commits: pass; rg reference checks: pass; compose build and Hub binary: not run
risks: The refresh owner is undecided between the Hub and TeslaMate. <open security finding>. Hub deployment location is unknown from docs.
questions_for_g: Where does the Hub run today (VPS, this Mac, lab)? Has the 12 October first managed refresh run, and which system refreshes tokens now?
### Findings

1. exists
- hub/compose.yaml:4-61: service hub (read_only, cap_drop ALL, loopback publish 127.0.0.1:8443, volume teslatlas-hub-data, healthcheck); volume-init service at :45-56.
- hub/Dockerfile:5,45: builder rust:1.98-bookworm and runtime debian:13-slim, both digest-pinned.
- hub/packaging/docker/config.toml:4-10: data_dir, bind 0.0.0.0:8443 inside container, public_url placeholder.
- hub/packaging/linux/teslatlas-hub.service:1-35: systemd unit, User teslatlas, ProtectSystem=strict, empty capability set, OnFailure terminal-failure target.
- hub/packaging/linux/: command-proxy and fleet-telemetry units, terminal-failure target, pre/post install scripts.
- hub/docs/operations/backup-and-recovery.md:1-159: data backup and verify steps; excludes signing keys and TLS identity (:24-29).
- hub/docs/architecture/security-model.md:3-37: assets, trust boundaries, defaults.
- hub/docs/guides/fleet-setup.md:10-12, 94-103, 157, 354-383: stored credentials, prompt-only secret entry, rotation preflight, virtual-key commands.
- teslatlas-home-assistant/compose.yaml:1-12: HA 2026.8.3 by tag, host network, read-only custom component.
- docs/development/MASTER_PLAN.md:436-468: Authorisations and standing limits (no VPS or production deployment, no CI, TeslaMate stays refresh owner).
- docs/development/MASTER_PLAN.md:542-569: 22 security findings with dispositions.
- hub/.github/: issue template, release.yml, SECURITY.md; no workflows directory.

2. works
- clean-development doctor: all ok; storage external (4TB mounted); runtime 0.6.6; 0 unfinished recovery transactions.
- sh -n on hub/packaging/docker/initialize-volume.sh, prepare-volumes.sh and hub/packaging/linux/preinst, postinst, prerm, postrm: pass (syntax only).
- git cat-file -t in hub/: 7f3f114, f269f66, 215b56b, e73ce37, e3e1b75 exist; 215b56b is on main; checkout HEAD 734fc0a.
- rg: teslatlas-hub-terminal-failure.target exists and is in hub/provenance-manifest.json:473; unit references resolve.
- rg -c TODO|FIXME in hub storage, auth, packaging, scripts: 0.

3. broken
- none found by the commands run. Compose, healthcheck, backup and restore are unverified.

4. dead candidates
- none confirmed. prepare-volumes.sh is referenced by hub/scripts/test-docker-packaging.sh and hub/docs/guides/install-docker.md.
- Archived trees (docs/development/archive/, hub/docs/development/archive/2026-09-25-pre-programme/) are archived by design.

5. contradictions
- Refresh owner: security-model.md:19 says the resident collector is the sole refresh owner; MASTER_PLAN.md:468 says TeslaMate remains refresh owner; :372 says never two owners; :448 authorises the Hub's first managed refresh. Current owner not recorded.
- Backup: <open security finding>
- Security status: MASTER_PLAN.md:554-569 shows fixed and closed entries; :466 pauses Goal 2 development. Deployed line not stated.
- Roles (neighbouring): AGENTS.md names a Claude Opus manager; MASTER_PLAN.md:461-466 names Codex leads as dispatcher.

6. open questions
- Where the Hub runs today: settle by $TESLATLAS_LAB/v7/ receipts or owner statement.
- First managed refresh (MASTER_PLAN.md:448) run status: settle by receipts and hub/src/collection refresh path (not read).
- Fix commits on the deployed line: git merge-base --is-ancestor 7f3f114 734fc0a plus the release tag.
- Compose build and healthcheck: docker compose config with the three env variables, non-production context.
- Backup token row AEAD: hub/src/storage/data_recovery.rs:235,325,470,584 (not read).
- Neighbouring area: five unexpected dot-folders in ~ (doctor WARN).
