# TM450-PIN - require source release 4.5.0

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` (lane label tesatlas-TM450-PIN; all rules apply).
New branch from main 2012bb8b in magrathean-uk/tesatlas-hub. G asked (19 Nov 2026) to bump the
required source release to v4.5.0 (released 17 Nov 2026).

## Evidence (lead, from public interfaces only; never open the source project's code)
- Release notes v4.5.0: no migrations, tables, columns or enums changed. Behaviour change:
  the source now adds missing elevation to every ended drive and updates its ascent and
  descent, including drives closed long after and imported drives, so existing drive rows can
  change values after the Hub has imported them.
- GitHub compare v4.4.0...v4.5.0 lists no file under the migrations directory.
- Tag v4.5.0 is commit 83652a688ef4ff2118572e9f48c49807e348453f (v4.4.0 is 42d187da...).
- So the migration set is the v4.4.0 one: 107 migrations, newest 20261014120000, same set hash.

## Task
1. src/import/source_db/schema.rs: add the v4.5.0 reviewed set (revision above, release
   "4.5.0", the v4.4.0 hash, count and newest) and make it the revision new imports write.
   Keep v4.4.0 as an accepted set for artefacts already published; database evidence cannot
   tell 4.4.0 from 4.5.0, so admission is unchanged. Update the module docs.
2. docs/releases/source-schema-compatibility.md and docs/releases/migration.md: a v4.5.0 entry
   (no schema delta; the elevation backfill note).
3. App: HubSourceCheckResult.requiredSourceRelease "4.5.0" and every "4.4.0 or later" string in
   every Localizable.strings file changed to 4.5.0 (the version number only).
4. Check, by reading the Hub code, what the Hub does when an already-imported closed drive's
   elevation, ascent or descent changes in the source (later refresh, re-import, parity or
   digest checks). If it would fail, refuse or silently keep stale values in a way that breaks
   an import or refresh, fix it if small and in the import area with a test; otherwise record
   it in notes.md for the lead.
5. Tests for the schema change, the renamed revision in any provenance test, clippy, four gates
   through the lane; app tests through the lane once (exit 75 means NOT RUN).
6. Commit with pathspecs, conventional messages. Notes at /Users/owner/dev/source/teslatlas-service/.plan/work/TM450-PIN/notes.md.

## Limits
No source-project code opened, no Tesla traffic, no Keychain, no VPS access, no docs/legal,
no private paths in commits. Never end your turn while a lane job runs: wait for its .done.

## Done when
Pin, docs and app text say 4.5.0, tests and gates pass, step 4 is answered. RESULT block.
