# Brief REV-CX-FIX-COLLECT - review of four review-issue fix batches

Hub repository /Users/owner/dev/source/teslatlas-service/hub, all cut from main 2012bb8b, frozen. Read with git show, git diff
2012bb8b..<commit>, git grep; do not check out or build. Issue text: gh issue view N --repo
magrathean-uk/tesatlas-hub (read only). Writer notes in /Users/owner/dev/source/teslatlas-service/.plan/work/<task>/notes.md.
- FIX-B3 d84205dc: collector live loop, #115 #114 #85.
- FIX-B3b ca71305e: quiet stream stop before the credential wait, #86 (rule: no unsubscribe before the credential outcome is known).
- FIX-B4 37a88204: #26 failed handback fails observe; #101 polling reply ordered by latest valid group time; #102 whole-window coverage only for a car with an observation in the window.
- FIX-B5 f53e42bf: import source reader, #59 #67 #69 #68 #64.

Task: correctness only. Does each fix close its issue without breaking the stream, collector,
coverage or import paths; can any path now send Tesla traffic outside an open window, lose or
reorder stored data, or hang? Report each defect once with file, line and a concrete failure.
No style. One pass.
Output: /Users/owner/dev/source/teslatlas-service/.plan/work/REV-CX-FIX-COLLECT/findings.md: per batch, verdict approve or changes required, then findings.
