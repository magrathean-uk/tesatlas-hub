## RESULT M03-T01
status: partial
summary: Rehearsal identity is thin: one handover line only (pg 18.6, 127.0.0.1:<port>, dump of 23 Oct 2026, "tokens table excluded"). Its data dir no longer exists and nothing listens on 54329. The dump file, sha256, times, schema version and exclusion evidence are not recorded anywhere I found. Row counts skipped (server down, not to be started). The 30 Sep full-dump snapshot is recorded separately as the nearest verified receipt, and the DEC-002 procedure and fresh-dump request contents are written.
changes: /Users/owner/dev/source/teslatlas-service/.plan/work/M03-T01/source.md
verification: test -s .plan/work/M03-T01/source.md - pass; pg_isready 127.0.0.1:<port> - no response
risks: M03-T02 has no usable rehearsal source until the store-copy is located or re-restored; the token exclusion is unproven; the 30 Sep snapshot includes tokens, so using it needs a guard decision.
questions_for_g: Where is the store-copy pg18 data directory and the 23 Oct dump file? If they are lost, may M03-T02 re-restore from the 30 Sep archive (tokens included) with the token tables dropped and recorded, or do you want a fresh 23 Oct-style dump?
