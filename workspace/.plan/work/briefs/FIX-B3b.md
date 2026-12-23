# FIX-B3b - quiet stream stop for #86

Read `/Users/owner/dev/source/teslatlas-service/.plan/work/briefs/DAY-RULES.md` (lane label tesatlas-FIX-B3b; all rules apply).
New branch from main 2012bb8b in magrathean-uk/tesatlas-hub.

Read issue #86 (`gh issue view 86 --repo magrathean-uk/tesatlas-hub`, read only) and
/Users/owner/dev/source/teslatlas-service/.plan/work/FIX-B3/notes.md. Lead's ruling: keep the pinned rule (no unsubscribe before the
credential outcome is known); add a quiet stream stop with no unsubscribe in
tesla_stream/session.rs and use it on that path. Smallest change, a test that fails before and
passes after, one commit ending "Fixes #86", focused tests and clippy through the lane, four
gates, notes at /Users/owner/dev/source/teslatlas-service/.plan/work/FIX-B3b/notes.md, RESULT block. No Tesla traffic, no Keychain,
no docs/legal, no private paths in commits.
