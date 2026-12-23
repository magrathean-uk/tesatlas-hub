## RESULT M08-T35
status: done
summary: Address lookup is off by default with no default provider, so `enabled = true` without an endpoint is refused. Onboarding has one optional offer that names OpenStreetMap Nominatim and says positions are sent to it, and Settings can change the answer. The zoom sent stays 18, so the lead's privacy-notice draft states 18 instead of 19. `docs/legal/privacy.md` is not edited. The work was committed in round 1 as 3a3d5381 and 01b4c4bf; round 2 only ran verification and wrote the notes.
changes: src/runtime/config.rs, src/geo/geocoder/request.rs, the geocoder, configuration, diagnostics and collector tests, docs/guides/configuration.md, macos/TesatlasHubApp HubController.swift, OnboardingWindowController.swift, HubNavigationBar.swift (Settings row), MainWindowController.swift, plus the onboarding app tests. HubNavigationBar.swift and MainWindowController.swift are outside the acceptance block's file list, but "Settings can change it later" needs them.
verification: `cargo test --locked --lib -- c7_ geocoder config` through the lane: pass (165 passed, 0 failed, 4 ignored). The AppKit `OnboardingWindowControllerTests` and `OnboardingHubControllerTests` through the lane: pass (xcresult Passed, 192 passed, 0 failed). The four gates (layout, provenance, own-code, name policy --strict) all pass. Cargo check and clippy were clean in round 1.
risks: The privacy-notice change is drafted in notes.md and is not applied; it needs the owner. HubNavigationBar.swift and MainWindowController.swift were touched beyond the block's file list.
questions_for_g: none

Notes are at hub/.plan/work/M08-T35/notes.md.
