# Brief DESIGN-CHARGE-CONTINUITY - one rule table for charge records that cross a window boundary

<task>
Read-only design. Real case on G's Hub (<date>): window 22 recorded a charge already in progress with 9.5 kWh where 8.90 were added in the span, because the record took the car's whole session counter after the old rule's mixed-source odometer test reset its baseline. Three implementation rounds (branch task/CHARGE-SEGMENT-ENERGY-cse, 05d5c753 then 8826e4ad and 61fd8b0f) each fixed the cases raised and opened new ones; the two Codex reviews list them all: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-CSE/findings.md and /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-RECHECK-CSE/findings.md; author notes /Users/owner/dev/source/teslatlas-service/.plan/work/CHARGE-SEGMENT-ENERGY/notes.md. The lead parks that branch and changes approach: design first. One outcome: a design note with a single rule table that decides, for a charge record that starts or ends at a window boundary, the baseline and whether the session fee applies, for every case in both reviews plus the real case (new plug-in after a window opens; continuation across a hand-back with and without a restart or an upgrade; counter dips within the existing tolerance; real car resets; coarse and fine odometer movement; Complete then top-up with the cable in; recovered gap charges; known-zero and unknown opening counters; idle vehicles, including ones that never charge), each with the expected rows and fees, and the evidence the Hub actually has for each decision (the stored window-end mark, parked snapshot, cable state, odometer sources, counter history). Then split the work into tasks of one outcome each, with files and tests (each review case becomes a test).
</task>

<rules>
Read hub code with `git -C /Users/owner/dev/source/teslatlas-service/hub show <ref>:<path>` and `git grep` on main and on task/CHARGE-SEGMENT-ENERGY-cse (never check out or build). No Hub, service, network or Keychain access. You may use up to three Haiku Explore subagents. Never open TeslaMate's source. UK English, no em dashes.
</rules>

<output>
/Users/owner/dev/source/teslatlas-service/.plan/work/DESIGN-CHARGE-CONTINUITY/design.md. End with the RESULT block, at most 8 lines: the core rule in two sentences, the tasks in order with model and Tier, and any case the Hub cannot decide from its evidence.
</output>
