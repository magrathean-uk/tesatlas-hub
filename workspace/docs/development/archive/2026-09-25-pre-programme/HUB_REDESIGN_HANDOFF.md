# Hub redesign handoff

Updated 2026-09-22 after local cleanup.

The accepted redesign source lineage is `478a9139bfe11385bf2c9a3faad947f4419510f6`,
with the reconciled source/metadata successor `b86bdf17998ea34cf231fbc12089494f8dbff478`
published to `main` before this cleanup update. The implementation provides the
approved main navigation and the corrected onboarding behavior: stable title
placement, hidden app navigation and service chrome during onboarding, no generic
step progress, and completion routing to Overview.

The prior independent review, native suite and visual captures remain historical
results for those exact bytes. Their external candidate directories, runtime
receipts, screenshots and recovery copies were deleted at the owner's request. No
app, backend, LaunchAgent or service is currently selected or running.

A future handoff must build a new candidate from `main`, compare the actual rendered
states to the approved source-controlled design references, exercise onboarding and
real controls, and produce fresh identities. This document does not authorize
packaging, distribution, real Tesla access or work in the separate `app/`.
