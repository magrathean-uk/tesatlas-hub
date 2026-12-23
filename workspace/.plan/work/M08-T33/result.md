## RESULT M08-T33
status: done
summary: HubTestScratchTests failed on one offender, HubRenameMigrationTests.swift:202, which used temporaryDirectory; it now uses HubTestScratch.fixtureRoot (commit 7096a483, guard unchanged). The onboarding test failed only as "signal kill" and passes in a focused run and in the whole run; the Fleet branch holds no fix for it. Not reproduced, so no app code changed; the likely cause is the stalled DevelopmentEventLogTests run that M08-T28 addresses. All 29 classes pass, 905 of 905.
changes: macos/TesatlasHubApp/TesatlasHubAppTests/HubRenameMigrationTests.swift
verification: appkit focused HubTestScratchTests and OnboardingWindowControllerTests pass (168/168); app-all.sh APP RESULT 0 (905/905); verify-repository-layout, verify-provenance, verify-own-code, verify-name-policy --strict all pass
risks: the onboarding "signal kill" cause is inferred, not reproduced, so confirm it in the next night run
questions_for_g: none
