// SPDX-License-Identifier: AGPL-3.0-only

import AppKit
import os

enum HubOnboardingPath: Equatable {
    case newInstallation
    case migration
}

enum HubOnboardingProvider: Equatable {
    case fleet
    case legacy
}

/// Whether the Fleet API card is offered (M09-T12). The build-time default stays off until the
/// Fleet set-up is proven in the lab; tests switch it on. The owner sign-in stays first and the
/// default whether or not Fleet is offered.
enum HubFleetOnboarding {
    static let offeredByDefault = false
    /// Read by the provider page, the Tesla account menu, Status and every route this window
    /// builds or renders. Only test code changes it.
    static var isOffered: Bool {
        get { offered.withLock { $0 } }
        set { offered.withLock { $0 = newValue } }
    }
    private static let offered = OSAllocatedUnfairLock(initialState: offeredByDefault)

    /// A state that names the Fleet route while Fleet is not offered falls back as the provider
    /// page does: to the owner sign-in. Applied to the preview environment, an explicit first
    /// route, navigation and every render, so no Fleet screen is built with the switch off.
    static func offered(_ state: HubOnboardingState) -> HubOnboardingState {
        guard state.route == .fleet || state.provider == .fleet, !isOffered else { return state }
        var fallback = state
        fallback.provider = .legacy
        if fallback.route == .fleet { fallback.route = .legacy }
        return fallback
    }
}

/// The Fleet route's steps, in the order of a first set-up (M09-T19a interface, section 10, with
/// DEC-222): the cost consent comes before the sign-in, because the redeem and `discover` list the
/// cars and Tesla bills that request. The last page shows the car and runs `setup-fleet activate`.
enum HubFleetStep: Equatable {
    case prerequisites
    case details
    case publicKey
    case consent
    case signIn
    case vehicles
    case start

    var previous: HubFleetStep? {
        switch self {
        case .prerequisites: return nil
        case .details: return .prerequisites
        case .publicKey: return .details
        case .consent, .signIn: return .publicKey
        case .vehicles, .start: return .signIn
        }
    }
}

enum HubOnboardingCompletion: Equatable {
    case configured
    case hubStarted
}

enum HubOnboardingOperation {
    case importing
    case setup
}

final class HubOnboardingChromeView: NSVisualEffectView {
    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        material = .headerView
        blendingMode = .withinWindow
        state = .active
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
}

final class HubFormPopUpButton: NSPopUpButton {
    static let surfaceCornerRadius: CGFloat = 6

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect, pullsDown: false)
        configureSurface()
    }

    required init?(coder: NSCoder) {
        super.init(coder: coder)
        configureSurface()
    }

    private func configureSurface() {
        isBordered = false
        controlSize = .regular
        font = HubTypography.body
        contentTintColor = HubPalette.foreground
        focusRingType = .default
    }

    override var alignmentRectInsets: NSEdgeInsets { NSEdgeInsetsZero }
    override var focusRingMaskBounds: NSRect { bounds }

    override func drawFocusRingMask() {
        NSBezierPath(roundedRect: bounds,
                     xRadius: Self.surfaceCornerRadius,
                     yRadius: Self.surfaceCornerRadius).fill()
    }

    override func draw(_ dirtyRect: NSRect) {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            let surface = bounds.insetBy(dx: 0.5, dy: 0.5)
            let path = NSBezierPath(roundedRect: surface,
                                    xRadius: Self.surfaceCornerRadius,
                                    yRadius: Self.surfaceCornerRadius)
            NSColor.textBackgroundColor.setFill()
            path.fill()
            HubPalette.border.setStroke()
            path.lineWidth = 1
            path.stroke()
        }
        super.draw(dirtyRect)
    }
}

enum HubOnboardingRoute: Equatable {
    case welcome
    case choose
    case provider
    case fleet
    case legacy
    case migration
    case verify
    case finish
}

struct HubOnboardingState: Equatable {
    var route: HubOnboardingRoute = .welcome
    var path: HubOnboardingPath = .newInstallation
    var provider: HubOnboardingProvider = .legacy

    var step: Int {
        switch route {
        case .welcome: return 1
        case .choose: return 2
        case .provider, .fleet, .legacy, .migration: return 3
        case .verify: return 4
        case .finish: return 5
        }
    }

    mutating func advance() {
        switch route {
        case .welcome:
            route = .choose
        case .choose:
            route = path == .newInstallation ? .provider : .migration
        case .provider:
            route = provider == .fleet && HubFleetOnboarding.isOffered ? .fleet : .legacy
        case .fleet, .legacy, .migration:
            route = .verify
        case .verify:
            route = .finish
        case .finish:
            break
        }
    }

    mutating func back() {
        switch route {
        case .choose:
            route = .welcome
        case .provider, .migration:
            route = .choose
        case .fleet, .legacy:
            route = .provider
        case .verify where path == .migration:
            route = .migration
        case .welcome, .verify, .finish:
            break
        }
    }
}

enum HubOnboardingDismissalPolicy: Equatable {
    case firstRun
    case accountManagement
}

/// The invisible control laid over a choice card. A native radio button's cell only tracks
/// its own radio and title, so a click on the card's empty space or icon often did nothing.
/// This one selects on a mouse-up that ends inside its whole bounds, on the first click even
/// when the window is not yet key, and keeps the radio's keyboard and accessibility behaviour.
final class HubChoiceRowButton: NSButton {
    private var pressStartedHere = false

    override var acceptsFirstResponder: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func hitTest(_ point: NSPoint) -> NSView? {
        guard !isHidden, frame.contains(point) else { return nil }
        return self
    }

    override func mouseDown(with event: NSEvent) {
        guard isEnabled else { return }
        pressStartedHere = true
    }

    override func mouseUp(with event: NSEvent) {
        defer { pressStartedHere = false }
        guard isEnabled, pressStartedHere,
              bounds.contains(convert(event.locationInWindow, from: nil)) else { return }
        withExtendedLifetime(self) { _ = sendAction(action, to: target) }
    }
}
