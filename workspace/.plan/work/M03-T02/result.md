## RESULT M03-T02
status: done
summary: Hub 194ab09 (binary sha256 089afbdb…ca45c0f): one cold and three warm imports, all exit 0, <count> projected rows each. Cold 783 s wall, 405 s user, 154 s sys, 565 MiB peak footprint, store 2,411 MiB. Warm median of three: 791 s wall, 380 s user, 120 s sys, 553 MiB footprint, store 2,411 MiB. Wall met (ceiling 1,260 s); user CPU, system CPU, footprint and store missed (details under Findings). Row parity is yes for every covered table. These are rehearsal figures under shared load.
changes: .plan/work/M03-T02/receipt.md, .plan/work/M03-T02/progress.md; raw files in ~/dev/machine/records/teslatlas/hub-evidence/M03-T02/attempt-2/
verification: the Done-when command (receipt non-empty, evidence folder exists, parent mode 700) passes; all four runs exit 0; per-table counts match.
risks: 1) "Cold" is fresh store with warm host caches (no sudo to purge); my first cold launch was killed by my own foreground call and is not counted. 2) Run starts were at 1-minute load 4.9 to 8.6, so CPU and footprint are inflated somewhat; M03-T07 is the formal measurement. 3) Runs 2 to 4 were not table-counted, only run 1; they match on projected rows and store bytes.
questions_for_g: none

### Findings
- Ceilings:
  - Wall: met. 783 s cold, 791 s warm median against 1,260 s.
  - User CPU: missed. 405 s cold and 380 s warm against about 250 s.
  - System CPU: missed. 154 s cold and 120 s warm against 90 s.
  - Footprint: missed. 565 MiB cold (+6.6 %) and 553 MiB warm (+4.3 %) against 530 MiB; run 3 alone was under at 511 MiB.
  - Store: missed by 62 MiB (+2.6 %), which is about the corpus growth.
- Corpus: this restore has <count> drives and <count> positions. B0's had <count> drives and <count> positions (positions +3.0 %).
- Parity (distinct keys, source against store):

| table | source | store |
|---|---|---|
| cars | 1 | 1 |
| car_settings | 1 | 1 |
| drives | <count> | <count> |
| charging_processes | <count> | <count> |
| charges | <count> | <count> |
| positions | <count> | <count> |
| states | <count> | <count> |
| updates | <count> | <count> |
| geofences | <count> | <count> |

  - Addresses (<count> in the source) and settings are not stored as counted tables; the receipt flags them as unchecked.
- M03-T03 items forced:
  - CPU: single serialisation, one stage and one pack verification. The `finalizing` phase is 521 to 711 s of the 679 to 849 s wall.
  - Footprint: `temp_store=FILE` with a bounded cache (small miss).
  - Store: none forced by the 2.6 % miss alone.
  - Wall: none.
- The PostgreSQL copy at 127.0.0.1:<port> is left running. No job of mine is running.
